//! Socket.IO realtime client.
//!
//! Adopts `socketio-next =0.2.1` (exact pin, rustls) behind
//! [`crate::realtime::RealtimeTransport`]. Dokk owns:
//!
//! - CONNECT auth `{"token": <access JWT>}` re-evaluated on every reconnect
//!   from a shared [`TokenStore`] (rule 2).
//! - In-place rotation via `user-join` `{"auth":{"token":<new>}}`.
//! - `events:chat` `{chat_id, data:{type:"join"|"leave"}}` with re-join
//!   after every reconnect (server rooms are per-sid).
//! - [`decode_envelope`]: `events` envelopes → [`RealtimeEvent`], with
//!   [`SequenceTracker`] dup-skip / gap→resync.
//! - No browser-marker headers (the client is a plain websocket upgrade).
//!
//! ## Build matrix (R7)
//!
//! native + `realtime` feature: full engine. WASM / feature-off: decoding
//! layer compiles; [`SocketIoRealtime`] returns [`OwuiError::NotImplemented`].
//! The [`RealtimeTransport`] trait is ungated.
//!
//! `session_id` for completions is the socket.io **sid** (rule 3) —
//! never fabricated, `None` while disconnected.

use async_trait::async_trait;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};
use tokio::sync::broadcast;

use crate::auth::SessionTokens;
use crate::error::OwuiError;
use crate::realtime::{
    EventEnvelope, RealtimeEvent, RealtimeEventReceiver, RealtimeTransport,
    DELTA_FUNCTION_CALL_ARGUMENTS, DELTA_OUTPUT_TEXT, DELTA_REASONING_TEXT, ITEM_ADDED, ITEM_DONE,
    KIND_CHAT_COMPLETION, KIND_CHAT_MESSAGE_ERROR, KIND_CHAT_TITLE, KIND_RESPONSE_COMPLETION,
    KIND_SOURCE, KIND_STATUS, REALTIME_CHANNEL_CAPACITY,
};

#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
use crate::realtime::{EVENTS_CHAT_EVENT_NAME, EVENTS_EVENT_NAME, USER_JOIN_EVENT_NAME};

#[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
use crate::realtime::REALTIME_NOT_IMPLEMENTED_HINT;

#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
use std::collections::BTreeSet;
#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
use std::time::Duration;

#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
use socketio_next::{Client, ClientBuilder, ConnectionState, Event, TransportType};

#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
use crate::error::scrub_secrets;

/// Socket.IO endpoint path (websocket-only; trailing slash is the
/// socket.io-client convention, normalized by the builder).
pub const SOCKETIO_PATH: &str = "/ws/socket.io/";

// Wire payload builders (ungated)

/// CONNECT auth dict (`socket/main.py:742-754`). Exactly `{"token": ...}`.
#[must_use]
pub fn connect_auth_payload(token: &str) -> Value {
    json!({ "token": token })
}

/// `user-join` in-place rotation payload (`socket/main.py:801-805`).
/// Exactly `{"auth":{"token": ...}}`.
#[must_use]
pub fn rotation_payload(token: &str) -> Value {
    json!({ "auth": { "token": token } })
}

/// `events:chat` join payload (`socket/main.py:1099-1113`).
/// Exactly `{chat_id, data:{type:"join"}}` — no invented wrappers.
#[must_use]
pub fn join_payload(chat_id: &str) -> Value {
    json!({ "chat_id": chat_id, "data": { "type": "join" } })
}

/// `events:chat` leave payload (`socket/main.py:1099-1113`).
#[must_use]
pub fn leave_payload(chat_id: &str) -> Value {
    json!({ "chat_id": chat_id, "data": { "type": "leave" } })
}

// Token store (rule 2 rotation seam)

/// Latest-access-token store shared between the auth refresher, the
/// `auth_with` CONNECT callback (re-evaluated on every reconnect), and
/// [`RealtimeTransport::rotate_token`].
///
/// Cheap to clone; all clones see the same token. Never echoes the token
/// through `Debug` (R9).
#[derive(Clone, Default)]
pub struct TokenStore {
    token: Arc<StdMutex<Option<String>>>,
}

impl std::fmt::Debug for TokenStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenStore")
            .field("token", &self.get().map(|_| "<redacted>"))
            .finish()
    }
}

impl TokenStore {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace the stored token.
    ///
    /// # Panics
    ///
    /// Only if another thread panicked while holding the lock (impossible
    /// in this crate: critical sections never panic).
    pub fn set(&self, token: &str) {
        *self.token.lock().expect("token store poisoned") = Some(token.to_string());
    }

    /// The latest token, if any.
    ///
    /// # Panics
    ///
    /// As [`TokenStore::set`].
    #[must_use]
    pub fn get(&self) -> Option<String> {
        self.token.lock().expect("token store poisoned").clone()
    }

    /// Drop the stored token (hygiene on disconnect, R9).
    ///
    /// # Panics
    ///
    /// As [`TokenStore::set`].
    pub fn clear(&self) {
        *self.token.lock().expect("token store poisoned") = None;
    }
}

// Sequence tracking (ungated)

/// Per-message sequence observation result (`Chat.svelte:1828-1876`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequenceObservation {
    /// The event carries no `sequence`; no tracking applies.
    Unsequenced,
    /// In-order (or first) event — apply it.
    Apply,
    /// `sequence <= last` — a duplicate; skip it.
    Duplicate,
    /// `sequence > last + 1` — a gap; the consumer must re-fetch the chat
    /// over REST (the server stays the source of truth, R8).
    Gap {
        /// Last applied sequence (`None` before the first tracked event).
        last: Option<i64>,
        /// The sequence that exposed the gap.
        got: i64,
    },
}

/// Per-`(chat_id, message_id)` monotonic sequence tracker.
///
/// Duplicates skipped, gaps → resync, `done:true` clears, unsequenced snapshot resets
/// (mirrors `Chat.svelte:1828-1876`).
#[derive(Debug, Default)]
pub struct SequenceTracker {
    last: HashMap<(String, String), i64>,
}

impl SequenceTracker {
    /// Observe `sequence` for a message and record it unless duplicate.
    #[must_use]
    pub fn observe(
        &mut self,
        chat_id: &str,
        message_id: &str,
        sequence: Option<i64>,
    ) -> SequenceObservation {
        let Some(sequence) = sequence else {
            return SequenceObservation::Unsequenced;
        };
        let key = (chat_id.to_string(), message_id.to_string());
        let last = self.last.get(&key).copied();
        if let Some(last) = last {
            if sequence <= last {
                return SequenceObservation::Duplicate;
            }
        }
        let observation = if sequence > last.unwrap_or(0) + 1 {
            SequenceObservation::Gap {
                last,
                got: sequence,
            }
        } else {
            SequenceObservation::Apply
        };
        self.last.insert(key, sequence);
        observation
    }

    /// `done:true` — the stream is finished; forget its baseline.
    pub fn finish(&mut self, chat_id: &str, message_id: &str) {
        self.last
            .remove(&(chat_id.to_string(), message_id.to_string()));
    }

    /// Unsequenced output snapshot (approval pause) — drop the baseline
    /// so the resumed stream is not mistaken for a gap.
    pub fn reset(&mut self, chat_id: &str, message_id: &str) {
        self.finish(chat_id, message_id);
    }

    /// Forget every tracked stream (disconnect hygiene).
    pub fn clear(&mut self) {
        self.last.clear();
    }
}

// Envelope decoding (ungated)

/// Decode one `events` envelope into [`RealtimeEvent`]s with sequence tracking.
///
/// - `internal:true` → suppressed (rule 5). Unknown kinds → verbatim (rule 4).
/// - `response:completion` deltas → `Delta`/`ReasoningDelta`/`ToolArgsDelta`;
///   `output_item.added/done` → `ToolItem`.
/// - `chat:completion` → `Snapshot` or `Done`; error payload alongside `done`
///   also yields `Error`.
/// - Duplicates dropped; gaps emit [`RealtimeEvent::Resync`] before the newer
///   event.
#[must_use]
pub fn decode_envelope(
    envelope: &EventEnvelope,
    tracker: &mut SequenceTracker,
) -> Vec<RealtimeEvent> {
    if envelope.internal {
        return Vec::new();
    }
    let kind = envelope.data.kind.as_str();
    if !matches!(
        kind,
        KIND_RESPONSE_COMPLETION
            | KIND_CHAT_COMPLETION
            | KIND_SOURCE
            | KIND_STATUS
            | KIND_CHAT_MESSAGE_ERROR
            | KIND_CHAT_TITLE
    ) {
        return vec![unrecognized(envelope)];
    }
    let (Some(chat_id), Some(message_id)) =
        (envelope.chat_id.as_deref(), envelope.message_id.as_deref())
    else {
        return vec![unrecognized(envelope)];
    };
    match kind {
        KIND_RESPONSE_COMPLETION => {
            decode_response_completion(envelope, chat_id, message_id, tracker)
        }
        KIND_CHAT_COMPLETION => decode_chat_completion(envelope, chat_id, message_id, tracker),
        KIND_SOURCE => vec![RealtimeEvent::Source {
            chat_id: chat_id.to_string(),
            message_id: message_id.to_string(),
            source: envelope.data.data.clone(),
        }],
        KIND_STATUS => vec![RealtimeEvent::Status {
            chat_id: chat_id.to_string(),
            message_id: message_id.to_string(),
            status: envelope.data.data.clone(),
        }],
        KIND_CHAT_MESSAGE_ERROR => vec![RealtimeEvent::Error {
            chat_id: chat_id.to_string(),
            message_id: message_id.to_string(),
            message: error_message(
                envelope
                    .data
                    .data
                    .get("error")
                    .unwrap_or(&envelope.data.data),
            ),
        }],
        // chat:title data is a plain JSON string (middleware.py:4232).
        KIND_CHAT_TITLE => match envelope.data.data.as_str() {
            Some(title) => vec![RealtimeEvent::Title {
                chat_id: chat_id.to_string(),
                title: title.to_string(),
            }],
            None => vec![unrecognized(envelope)],
        },
        _ => vec![unrecognized(envelope)],
    }
}

fn unrecognized(envelope: &EventEnvelope) -> RealtimeEvent {
    RealtimeEvent::Unrecognized {
        envelope: envelope.clone(),
    }
}

/// Stringify an error payload: `{content: ...}` wrappers are unwrapped;
/// non-string content (objects) becomes JSON text. Never invents fields.
fn error_message(error: &Value) -> String {
    let content = error.get("content").unwrap_or(error);
    match content {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn decode_response_completion(
    envelope: &EventEnvelope,
    chat_id: &str,
    message_id: &str,
    tracker: &mut SequenceTracker,
) -> Vec<RealtimeEvent> {
    let data = &envelope.data.data;
    let sequence = data.get("sequence").and_then(Value::as_i64);
    let mut out = Vec::new();
    match tracker.observe(chat_id, message_id, sequence) {
        SequenceObservation::Duplicate => return out,
        SequenceObservation::Gap { last, got } => out.push(RealtimeEvent::Resync {
            chat_id: chat_id.to_string(),
            message_id: message_id.to_string(),
            last_sequence: last,
            got_sequence: got,
        }),
        SequenceObservation::Apply | SequenceObservation::Unsequenced => {}
    }
    match data.get("type").and_then(Value::as_str).unwrap_or("") {
        DELTA_OUTPUT_TEXT => match data.get("delta").and_then(Value::as_str) {
            Some(delta) => out.push(RealtimeEvent::Delta {
                chat_id: chat_id.to_string(),
                message_id: message_id.to_string(),
                delta: delta.to_string(),
                sequence,
            }),
            None => out.push(unrecognized(envelope)),
        },
        DELTA_REASONING_TEXT => match data.get("delta").and_then(Value::as_str) {
            Some(delta) => out.push(RealtimeEvent::ReasoningDelta {
                chat_id: chat_id.to_string(),
                message_id: message_id.to_string(),
                delta: delta.to_string(),
                sequence,
            }),
            None => out.push(unrecognized(envelope)),
        },
        DELTA_FUNCTION_CALL_ARGUMENTS => match data.get("delta").and_then(Value::as_str) {
            Some(delta) => out.push(RealtimeEvent::ToolArgsDelta {
                chat_id: chat_id.to_string(),
                message_id: message_id.to_string(),
                item_id: data
                    .get("item_id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                delta: delta.to_string(),
                sequence,
            }),
            None => out.push(unrecognized(envelope)),
        },
        ITEM_ADDED | ITEM_DONE => match data.get("item") {
            Some(item) => out.push(RealtimeEvent::ToolItem {
                chat_id: chat_id.to_string(),
                message_id: message_id.to_string(),
                item: item.clone(),
                completed: data.get("type").and_then(Value::as_str) == Some(ITEM_DONE),
            }),
            None => out.push(unrecognized(envelope)),
        },
        _ => out.push(unrecognized(envelope)),
    }
    out
}

fn decode_chat_completion(
    envelope: &EventEnvelope,
    chat_id: &str,
    message_id: &str,
    tracker: &mut SequenceTracker,
) -> Vec<RealtimeEvent> {
    let data = &envelope.data.data;
    let mut out = Vec::new();
    if data.get("done").and_then(Value::as_bool) == Some(true) {
        tracker.finish(chat_id, message_id);
        if let Some(error) = data.get("error").filter(|value| !value.is_null()) {
            out.push(RealtimeEvent::Error {
                chat_id: chat_id.to_string(),
                message_id: message_id.to_string(),
                message: error_message(error),
            });
        }
        out.push(RealtimeEvent::Done {
            chat_id: chat_id.to_string(),
            message_id: message_id.to_string(),
            // Vendor sends '' for unpersisted chats (middleware.py:7074);
            // normalize empty to None (P6).
            title: data
                .get("title")
                .and_then(Value::as_str)
                .filter(|title| !title.is_empty())
                .map(str::to_string),
            output: data
                .get("output")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            usage: data.get("usage").filter(|value| !value.is_null()).cloned(),
        });
        return out;
    }
    if let Some(output) = data.get("output").and_then(Value::as_array) {
        let sequence = data.get("sequence").and_then(Value::as_i64);
        match tracker.observe(chat_id, message_id, sequence) {
            SequenceObservation::Duplicate => return out,
            SequenceObservation::Gap { last, got } => out.push(RealtimeEvent::Resync {
                chat_id: chat_id.to_string(),
                message_id: message_id.to_string(),
                last_sequence: last,
                got_sequence: got,
            }),
            SequenceObservation::Unsequenced => {
                // Approval pause: the live stream drops its baseline.
                tracker.reset(chat_id, message_id);
            }
            SequenceObservation::Apply => {}
        }
        out.push(RealtimeEvent::Snapshot {
            chat_id: chat_id.to_string(),
            message_id: message_id.to_string(),
            output: output.clone(),
            sequence,
        });
        return out;
    }
    if let Some(error) = data.get("error").filter(|value| !value.is_null()) {
        out.push(RealtimeEvent::Error {
            chat_id: chat_id.to_string(),
            message_id: message_id.to_string(),
            message: error_message(error),
        });
        return out;
    }
    out.push(unrecognized(envelope));
    out
}

// Native engine (socketio-next; R7 cfg-gated)

/// Connection knobs for [`SocketIoRealtime::with_config`] (connect/ack timeout, backoff, retries).
#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
#[derive(Debug, Clone)]
pub struct SocketIoConfig {
    /// Timeout for the initial connect attempt (handshake + CONNECT).
    pub connect_timeout: Duration,
    /// Timeout awaiting `events:chat` / `user-join` acks.
    pub ack_timeout: Duration,
    /// Initial reconnect backoff delay.
    pub reconnection_delay: Duration,
    /// Maximum reconnect backoff delay.
    pub reconnection_delay_max: Duration,
    /// Reconnect attempt cap; `None` = unlimited.
    pub reconnection_attempts: Option<u32>,
}

#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
impl Default for SocketIoConfig {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(20),
            ack_timeout: Duration::from_secs(5),
            reconnection_delay: Duration::from_secs(1),
            reconnection_delay_max: Duration::from_secs(5),
            reconnection_attempts: None,
        }
    }
}

#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
struct NativeState {
    token: TokenStore,
    /// Chats joined on the current connection; re-joined after reconnect
    /// because server rooms are per-sid (`socket/main.py:1099-1113`).
    rooms: StdMutex<BTreeSet<String>>,
    tracker: StdMutex<SequenceTracker>,
    client: StdMutex<Option<Client>>,
    events_tx: broadcast::Sender<RealtimeEvent>,
}

#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
impl NativeState {
    fn client_handle(&self) -> Result<Client, OwuiError> {
        self.client
            .lock()
            .expect("client slot poisoned")
            .clone()
            .ok_or_else(|| OwuiError::Network("realtime not connected".into()))
    }

    /// Decode and broadcast one incoming `events` payload. Non-envelope payloads dropped (rule 4).
    fn ingest(&self, event: &Event) {
        let Ok(envelope) = event.arg::<EventEnvelope>(0) else {
            return;
        };
        let decoded = {
            let mut tracker = self.tracker.lock().expect("sequence tracker poisoned");
            decode_envelope(&envelope, &mut tracker)
        };
        for decoded_event in decoded {
            let _ = self.events_tx.send(decoded_event);
        }
    }

    /// Re-join tracked chat rooms after (re)connect; refused joins drop from set.
    async fn rejoin_rooms(&self, client: &Client, ack_timeout: Duration) {
        let rooms: Vec<String> = self
            .rooms
            .lock()
            .expect("room set poisoned")
            .iter()
            .cloned()
            .collect();
        for chat_id in rooms {
            let joined = client
                .emit_with_ack(EVENTS_CHAT_EVENT_NAME, join_payload(&chat_id), ack_timeout)
                .await
                .ok()
                .and_then(|payload| payload.arg::<bool>(0).ok())
                .unwrap_or(false);
            if !joined {
                self.rooms
                    .lock()
                    .expect("room set poisoned")
                    .remove(&chat_id);
            }
        }
    }
}

/// Map socketio-next failures onto [`OwuiError`], scrubbing any
/// server-supplied text (R9).
#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
fn map_socket_error(err: &socketio_next::Error) -> OwuiError {
    use socketio_next::Error as SioError;
    let message = scrub_secrets(&err.to_string());
    match err {
        SioError::ConnectRejected { .. } | SioError::InvalidAuth(_) => OwuiError::Auth(message),
        SioError::Json(_) | SioError::Protocol(_) => OwuiError::Decode(message),
        _ => OwuiError::Network(message),
    }
}

/// `socketio-next`-backed [`RealtimeTransport`] (native+realtime; R6 stub otherwise, R9 clean Debug).
pub struct SocketIoRealtime {
    base: String,
    events_tx: broadcast::Sender<RealtimeEvent>,
    #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
    state: Arc<NativeState>,
    #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
    config: SocketIoConfig,
}

impl std::fmt::Debug for SocketIoRealtime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SocketIoRealtime")
            .field("base", &self.base)
            .field("connected", &self.sid().is_some())
            .finish_non_exhaustive()
    }
}

impl SocketIoRealtime {
    /// Build a realtime client for a server URL (`http`/`https`; the
    /// socket.io path `/ws/socket.io` is appended by the engine).
    ///
    /// # Errors
    ///
    /// [`OwuiError::NotConfigured`] when the URL is invalid or not
    /// `http`/`https`.
    pub fn new(server_url: &str) -> Result<Self, OwuiError> {
        let parsed = url::Url::parse(server_url)
            .map_err(|e| OwuiError::NotConfigured(format!("invalid server URL: {e}")))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(OwuiError::NotConfigured(format!(
                "unsupported URL scheme `{}`",
                parsed.scheme()
            )));
        }
        let mut base = parsed.as_str().to_string();
        while base.ends_with('/') {
            base.pop();
        }
        let (events_tx, _) = broadcast::channel(REALTIME_CHANNEL_CAPACITY);
        Ok(Self {
            base,
            #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
            state: Arc::new(NativeState {
                token: TokenStore::new(),
                rooms: StdMutex::new(BTreeSet::new()),
                tracker: StdMutex::new(SequenceTracker::default()),
                client: StdMutex::new(None),
                events_tx: events_tx.clone(),
            }),
            #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
            config: SocketIoConfig::default(),
            events_tx,
        })
    }

    /// As [`SocketIoRealtime::new`], with explicit connection knobs.
    ///
    /// # Errors
    ///
    /// As [`SocketIoRealtime::new`].
    #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
    pub fn with_config(server_url: &str, config: SocketIoConfig) -> Result<Self, OwuiError> {
        let mut realtime = Self::new(server_url)?;
        realtime.config = config;
        Ok(realtime)
    }

    /// The socket.io connection id (**sid**) — the value completions must
    /// send as `session_id` while a realtime connection exists (rule 3,
    /// audit §2.1). `None` while disconnected or reconnecting; never
    /// fabricated, and never the PKCE auth-session id.
    ///
    /// # Panics
    ///
    /// Only if another thread panicked while holding the client-slot lock
    /// (impossible in this crate: critical sections never panic).
    #[must_use]
    pub fn sid(&self) -> Option<String> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
        {
            self.state
                .client
                .lock()
                .expect("client slot poisoned")
                .as_ref()
                .and_then(Client::id)
        }
        #[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
        {
            None
        }
    }
}

#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
impl SocketIoRealtime {
    async fn connect_native(&self, session: &SessionTokens) -> Result<(), OwuiError> {
        // Replace any previous connection; tracked rooms survive and are
        // re-joined by the state-change handler on the new CONNECT.
        let previous = self
            .state
            .client
            .lock()
            .expect("client slot poisoned")
            .take();
        if let Some(old) = previous {
            let _ = old.disconnect().await;
        }
        self.state.token.set(&session.access_token);

        let token = self.state.token.clone();
        let mut builder = ClientBuilder::new(self.base.clone())
            .path(SOCKETIO_PATH)
            .transport_type(TransportType::Websocket)
            .timeout(self.config.connect_timeout)
            .reconnection(true)
            // The 30 s server auth sweep disconnects expired sockets
            // (socket/main.py:514-545); reconnect picks up the fresh token.
            .reconnect_on_disconnect(true)
            .reconnection_delay(self.config.reconnection_delay)
            .reconnection_delay_max(self.config.reconnection_delay_max)
            // Re-evaluated before EVERY connect/reconnect (spike §6).
            .auth_with(move || {
                let token = token.clone();
                async move { connect_auth_payload(&token.get().unwrap_or_default()) }
            });
        if let Some(attempts) = self.config.reconnection_attempts {
            builder = builder.reconnection_attempts(attempts);
        }

        let shared = Arc::clone(&self.state);
        builder = builder.on(EVENTS_EVENT_NAME, move |event: Event, _client: Client| {
            let shared = Arc::clone(&shared);
            async move {
                shared.ingest(&event);
            }
        });

        let shared = Arc::clone(&self.state);
        let ack_timeout = self.config.ack_timeout;
        builder = builder.on_state_change(move |state: ConnectionState, client: Client| {
            let shared = Arc::clone(&shared);
            async move {
                if matches!(state, ConnectionState::Connected { .. }) {
                    shared.rejoin_rooms(&client, ack_timeout).await;
                }
            }
        });

        let client = builder
            .connect()
            .await
            .map_err(|err| map_socket_error(&err))?;
        *self.state.client.lock().expect("client slot poisoned") = Some(client);
        Ok(())
    }

    async fn room_request(&self, chat_id: &str, join: bool) -> Result<(), OwuiError> {
        let client = self.state.client_handle()?;
        let payload = if join {
            join_payload(chat_id)
        } else {
            leave_payload(chat_id)
        };
        let ack = client
            .emit_with_ack(EVENTS_CHAT_EVENT_NAME, payload, self.config.ack_timeout)
            .await
            .map_err(|err| map_socket_error(&err))?;
        let accepted = ack
            .arg::<bool>(0)
            .map_err(|e| OwuiError::Decode(format!("events:chat ack was not boolean: {e}")))?;
        if !accepted {
            return Err(OwuiError::Auth(format!(
                "server refused chat {}",
                if join { "join" } else { "leave" }
            )));
        }
        let mut rooms = self.state.rooms.lock().expect("room set poisoned");
        if join {
            rooms.insert(chat_id.to_string());
        } else {
            rooms.remove(chat_id);
        }
        Ok(())
    }

    async fn rotate_token_native(&self, session: &SessionTokens) -> Result<(), OwuiError> {
        // Update the store FIRST so a concurrent reconnect's auth_with
        // already presents the new token.
        self.state.token.set(&session.access_token);
        let client = self.state.client_handle()?;
        let ack = client
            .emit_with_ack(
                USER_JOIN_EVENT_NAME,
                rotation_payload(&session.access_token),
                self.config.ack_timeout,
            )
            .await
            .map_err(|err| map_socket_error(&err))?;
        let identity = ack
            .arg::<Value>(0)
            .map_err(|e| OwuiError::Decode(format!("user-join ack was not an object: {e}")))?;
        if identity.get("id").and_then(Value::as_str).is_some()
            && identity.get("name").and_then(Value::as_str).is_some()
        {
            Ok(())
        } else {
            Err(OwuiError::Auth(
                "user-join rotation refused by server".into(),
            ))
        }
    }

    async fn disconnect_native(&self) -> Result<(), OwuiError> {
        let client = self
            .state
            .client
            .lock()
            .expect("client slot poisoned")
            .take();
        if let Some(client) = client {
            client
                .disconnect()
                .await
                .map_err(|err| map_socket_error(&err))?;
        }
        self.state.rooms.lock().expect("room set poisoned").clear();
        self.state
            .tracker
            .lock()
            .expect("sequence tracker poisoned")
            .clear();
        self.state.token.clear();
        Ok(())
    }
}

#[async_trait]
impl RealtimeTransport for SocketIoRealtime {
    async fn connect(&self, session: &SessionTokens) -> Result<(), OwuiError> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
        {
            self.connect_native(session).await
        }
        #[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
        {
            let _ = session;
            Err(OwuiError::NotImplemented(
                REALTIME_NOT_IMPLEMENTED_HINT.into(),
            ))
        }
    }

    async fn join_chat(&self, chat_id: &str) -> Result<(), OwuiError> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
        {
            self.room_request(chat_id, true).await
        }
        #[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
        {
            let _ = chat_id;
            Err(OwuiError::NotImplemented(
                REALTIME_NOT_IMPLEMENTED_HINT.into(),
            ))
        }
    }

    async fn leave_chat(&self, chat_id: &str) -> Result<(), OwuiError> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
        {
            self.room_request(chat_id, false).await
        }
        #[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
        {
            let _ = chat_id;
            Err(OwuiError::NotImplemented(
                REALTIME_NOT_IMPLEMENTED_HINT.into(),
            ))
        }
    }

    async fn rotate_token(&self, session: &SessionTokens) -> Result<(), OwuiError> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
        {
            self.rotate_token_native(session).await
        }
        #[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
        {
            let _ = session;
            Err(OwuiError::NotImplemented(
                REALTIME_NOT_IMPLEMENTED_HINT.into(),
            ))
        }
    }

    async fn disconnect(&self) -> Result<(), OwuiError> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
        {
            self.disconnect_native().await
        }
        #[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
        {
            Err(OwuiError::NotImplemented(
                REALTIME_NOT_IMPLEMENTED_HINT.into(),
            ))
        }
    }

    fn events(&self) -> RealtimeEventReceiver {
        self.events_tx.subscribe()
    }
}

#[cfg(test)]
mod tests;
