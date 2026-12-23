//! Socket.IO realtime client — Lane 1.1.
//!
//! Spike verdict (`docs/spikes/socketio-client.md`, 2026-12-23): adopt
//! **`socketio-next =0.2.1`** (exact pin, rustls, live-verified against
//! python-socketio 5.16.2) behind [`crate::realtime::RealtimeTransport`].
//! The crate owns EIO4 / Socket.IO-v5 framing, websocket-only connect,
//! heartbeat, ack ids, and reconnect backoff. Dokk owns (this module):
//!
//! - CONNECT auth `{"token": <access JWT>}` with `auth_with` re-evaluated
//!   on **every** connect/reconnect from a shared [`TokenStore`]
//!   (`socket/main.py:742-754`; rule 2 — `SessionTokens` only, never an
//!   API key).
//! - In-place rotation via `user-join` `{"auth":{"token":<new>}}` with
//!   object ack `{id,name}` (`socket/main.py:801-805`). `session:refresh`
//!   is browser-cookie-only and is never used.
//! - `events:chat` `{chat_id, data:{type:"join"|"leave"}}` boolean ack
//!   (`socket/main.py:1064-1113`) and **re-join after every reconnect**
//!   (server rooms are per-sid).
//! - [`decode_envelope`]: the `events` envelope variants (message events
//!   `{chat_id, message_id, internal?, data}` `socket/main.py:1903-1913`;
//!   shared copies, typing, and data-only notices carry fewer keys — see
//!   [`EventEnvelope`]) → [`RealtimeEvent`], with [`SequenceTracker`]
//!   dup-skip / gap→[`RealtimeEvent::Resync`] (frontend ground truth
//!   `Chat.svelte:1828-1876`). Internal/subagent bookkeeping
//!   (`internal:true`) is suppressed natively (rule 5); variants this
//!   client does not decode surface verbatim as
//!   [`RealtimeEvent::Unrecognized`] (rule 4).
//! - No browser-marker headers: the client is a plain websocket upgrade
//!   with no `Origin`/`Referer`/`Sec-Fetch-*`/cookies (asserted against
//!   the pinned python fixture in `tests/realtime_fixture.rs`).
//!
//! ## Build matrix (R7)
//!
//! - native + cargo feature `realtime`: the full engine below.
//! - native without the feature, and all WASM targets: the pure decoding
//!   layer still compiles; [`SocketIoRealtime`] is an R6 stub returning
//!   [`OwuiError::NotImplemented`]. The [`RealtimeTransport`] trait itself
//!   is ungated.
//!
//! `session_id` for completions is the socket.io **sid** from [`SocketIoRealtime::sid`]
//! (rule 3, audit §2.1) — never fabricated, `None` while disconnected.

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

// ---------------------------------------------------------------------------
// Wire payload builders (pure, ungated — spellings pinned by the contract
// slice docs/api/domains/realtime.json and the vendor citations below)
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Shared token store (rule 2 rotation seam)
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Sequence tracking (pure, ungated)
// ---------------------------------------------------------------------------

/// Outcome of observing one sequenced event against the per-message
/// monotonic counter (`Chat.svelte:1828-1876`).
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
/// Mirrors the vendor frontend's `messageStreams` bookkeeping
/// (`Chat.svelte:1828-1876`): duplicates are skipped, gaps surface a
/// resync, `done:true` clears the stream, and an unsequenced output
/// snapshot (approval pause) resets the baseline.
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

// ---------------------------------------------------------------------------
// Envelope decoding (pure, ungated)
// ---------------------------------------------------------------------------

/// Decode one `events` envelope into product-facing [`RealtimeEvent`]s,
/// applying sequence tracking.
///
/// Contract: `docs/api/domains/realtime.json` (`x-dokk-events`,
/// `x-dokk-event-payloads`). Behavior:
///
/// - `internal:true` envelopes are suppressed (rule 5;
///   `socket/main.py:1906-1908`).
/// - `response:completion` deltas → `Delta` / `ReasoningDelta` /
///   `ToolArgsDelta`; `response.output_item.added/done` → `ToolItem`.
/// - `chat:completion` → `Snapshot` (output present) or `Done`
///   (`done:true`); an error payload alongside `done` also yields `Error`.
/// - `source` / `status` / `chat:message:error` / `chat:title` map to
///   their variants; anything else is surfaced verbatim as
///   [`RealtimeEvent::Unrecognized`] (rule 4 — never guessed).
/// - Message-scoped kinds require both ids: only the main event emitter
///   produces them and it always carries `chat_id` + `message_id`
///   (`socket/main.py:1903-1913`). Variant envelopes (typing, presence,
///   access/global notices — see [`EventEnvelope`]) and malformed message
///   events surface verbatim; ids are never fabricated.
/// - Duplicates are dropped; gaps emit [`RealtimeEvent::Resync`] before
///   the newer event (the consumer re-fetches the chat over REST).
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

// ---------------------------------------------------------------------------
// Native engine (socketio-next; R7 cfg-gated)
// ---------------------------------------------------------------------------

/// Connection knobs for [`SocketIoRealtime::with_config`].
///
/// Defaults follow the spike: ~20 s connect timeout, 5 s ack timeout,
/// socket.io-client backoff (1 s → 5 s), unlimited reconnect attempts.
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

    /// Decode one incoming `events` payload and broadcast it. All audited
    /// envelope variants parse (ids are optional — typing and data-only
    /// notices carry fewer keys); undecoded kinds surface as
    /// [`RealtimeEvent::Unrecognized`]. Payloads that are not even
    /// envelope-shaped are dropped — there is nothing contract-shaped to
    /// surface (rule 4).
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

    /// Re-join every tracked chat room after (re)connect. A refused join
    /// (access revoked, chat deleted) drops the room from the set so it is
    /// not retried forever; the caller can join again explicitly.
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

/// The `socketio-next`-backed [`RealtimeTransport`].
///
/// Native + cargo feature `realtime` only; other builds keep an R6 stub
/// (see module docs). Clone-free by design: share via `Arc` like the REST
/// client. All secret material stays out of `Debug` (R9).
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
mod tests {
    use super::*;
    use crate::realtime::EventData;

    fn envelope(kind: &str, data: Value) -> EventEnvelope {
        EventEnvelope {
            chat_id: Some("chat-1".into()),
            message_id: Some("msg-1".into()),
            internal: false,
            user_id: None,
            user: None,
            shared: None,
            data: EventData {
                kind: kind.into(),
                data,
            },
        }
    }

    fn delta(kind: &str, sequence: i64) -> EventEnvelope {
        envelope(
            KIND_RESPONSE_COMPLETION,
            json!({
                "type": kind,
                "item_id": "item-1",
                "output_index": 0,
                "content_index": 0,
                "delta": "He",
                "sequence": sequence,
            }),
        )
    }

    fn session(token: &str) -> SessionTokens {
        SessionTokens {
            session_id: "sess-1".into(),
            access_token: token.into(),
            refresh_token: None,
            expires_at_unix_ms: i64::MAX,
            refresh_expires_at_unix_ms: i64::MAX,
        }
    }

    // -- payload spellings (R4 wire shapes; vendor citations in docs) -----

    #[test]
    fn payload_spellings_are_exact() {
        assert_eq!(
            connect_auth_payload("synthetic-token"),
            json!({ "token": "synthetic-token" })
        );
        assert_eq!(
            rotation_payload("synthetic-token"),
            json!({ "auth": { "token": "synthetic-token" } })
        );
        assert_eq!(
            join_payload("chat-1"),
            json!({ "chat_id": "chat-1", "data": { "type": "join" } })
        );
        assert_eq!(
            leave_payload("chat-1"),
            json!({ "chat_id": "chat-1", "data": { "type": "leave" } })
        );
        // No invented wrappers / browser markers in any payload.
        for payload in [
            connect_auth_payload("t"),
            rotation_payload("t"),
            join_payload("c"),
            leave_payload("c"),
        ] {
            let object = payload.as_object().unwrap();
            assert!(object
                .keys()
                .all(|key| matches!(key.as_str(), "token" | "auth" | "chat_id" | "data")));
        }
    }

    // -- token store ------------------------------------------------------

    #[test]
    fn token_store_shares_latest_token_and_redacts_debug() {
        let store = TokenStore::new();
        let clone = store.clone();
        assert_eq!(store.get(), None);
        store.set("synthetic-token-a");
        assert_eq!(clone.get().as_deref(), Some("synthetic-token-a"));
        clone.set("synthetic-token-b");
        assert_eq!(store.get().as_deref(), Some("synthetic-token-b"));
        // Rotation composition: auth_with reads the latest store value.
        assert_eq!(
            connect_auth_payload(&store.get().unwrap()),
            json!({ "token": "synthetic-token-b" })
        );
        store.clear();
        assert_eq!(clone.get(), None);
        let debug = format!("{store:?}");
        assert!(!debug.contains("synthetic"), "{debug}");
    }

    // -- sequence tracker ---------------------------------------------------

    #[test]
    fn tracker_skips_duplicates_and_flags_gaps() {
        let mut tracker = SequenceTracker::default();
        assert_eq!(
            tracker.observe("c", "m", Some(1)),
            SequenceObservation::Apply
        );
        assert_eq!(
            tracker.observe("c", "m", Some(2)),
            SequenceObservation::Apply
        );
        assert_eq!(
            tracker.observe("c", "m", Some(2)),
            SequenceObservation::Duplicate
        );
        assert_eq!(
            tracker.observe("c", "m", Some(1)),
            SequenceObservation::Duplicate
        );
        assert_eq!(
            tracker.observe("c", "m", Some(5)),
            SequenceObservation::Gap {
                last: Some(2),
                got: 5
            }
        );
        // After the gap the newer baseline is recorded.
        assert_eq!(
            tracker.observe("c", "m", Some(6)),
            SequenceObservation::Apply
        );
        // Streams are per message.
        assert_eq!(
            tracker.observe("c", "other", Some(1)),
            SequenceObservation::Apply
        );
        // First event already jumping ahead of 1 is a gap from baseline 0.
        assert_eq!(
            tracker.observe("c", "fresh", Some(3)),
            SequenceObservation::Gap { last: None, got: 3 }
        );
        assert_eq!(
            tracker.observe("c", "m", None),
            SequenceObservation::Unsequenced
        );
    }

    #[test]
    fn tracker_finish_and_reset_clear_baseline() {
        let mut tracker = SequenceTracker::default();
        let _ = tracker.observe("c", "m", Some(4));
        tracker.finish("c", "m");
        assert_eq!(
            tracker.observe("c", "m", Some(1)),
            SequenceObservation::Apply
        );
        tracker.reset("c", "m");
        assert_eq!(
            tracker.observe("c", "m", Some(9)),
            SequenceObservation::Gap { last: None, got: 9 }
        );
        tracker.clear();
        assert_eq!(
            tracker.observe("c", "m", Some(1)),
            SequenceObservation::Apply
        );
    }

    // -- envelope decoding --------------------------------------------------

    #[test]
    fn decodes_text_and_reasoning_deltas() {
        let mut tracker = SequenceTracker::default();
        let events = decode_envelope(&delta(DELTA_OUTPUT_TEXT, 1), &mut tracker);
        assert_eq!(
            events,
            vec![RealtimeEvent::Delta {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                delta: "He".into(),
                sequence: Some(1),
            }]
        );
        let reasoning = envelope(
            KIND_RESPONSE_COMPLETION,
            json!({
                "type": DELTA_REASONING_TEXT,
                "item_id": "item-r",
                "output_index": 0,
                "content_index": 0,
                "delta": "thinking",
                "sequence": 2,
            }),
        );
        assert_eq!(
            decode_envelope(&reasoning, &mut tracker),
            vec![RealtimeEvent::ReasoningDelta {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                delta: "thinking".into(),
                sequence: Some(2),
            }]
        );
    }

    #[test]
    fn decodes_tool_argument_deltas() {
        let mut tracker = SequenceTracker::default();
        let env = envelope(
            KIND_RESPONSE_COMPLETION,
            json!({
                "type": DELTA_FUNCTION_CALL_ARGUMENTS,
                "item_id": "call-1",
                "output_index": 1,
                "delta": "{\"q\":",
                "sequence": 1,
            }),
        );
        assert_eq!(
            decode_envelope(&env, &mut tracker),
            vec![RealtimeEvent::ToolArgsDelta {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                item_id: "call-1".into(),
                delta: "{\"q\":".into(),
                sequence: Some(1),
            }]
        );
    }

    #[test]
    fn decodes_output_items_added_and_done() {
        let mut tracker = SequenceTracker::default();
        let item = json!({
            "type": "function_call",
            "id": "call-1",
            "call_id": "call-1",
            "name": "search",
            "arguments": "{}",
            "status": "in_progress",
        });
        for (kind, completed) in [(ITEM_ADDED, false), (ITEM_DONE, true)] {
            let sequence = i64::from(completed) + 1;
            let env = envelope(
                KIND_RESPONSE_COMPLETION,
                json!({
                    "type": kind,
                    "output_index": 0,
                    "item": item,
                    "sequence": sequence,
                }),
            );
            assert_eq!(
                decode_envelope(&env, &mut tracker),
                vec![RealtimeEvent::ToolItem {
                    chat_id: "chat-1".into(),
                    message_id: "msg-1".into(),
                    item: item.clone(),
                    completed,
                }]
            );
        }
    }

    #[test]
    fn decodes_snapshot_and_done() {
        let mut tracker = SequenceTracker::default();
        let output = json!([{
            "type": "message",
            "id": "msg-item-1",
            "status": "in_progress",
            "role": "assistant",
            "content": [{ "type": "output_text", "text": "Hi" }],
        }]);
        let snapshot = envelope(
            KIND_CHAT_COMPLETION,
            json!({ "output": output, "sequence": 1 }),
        );
        assert_eq!(
            decode_envelope(&snapshot, &mut tracker),
            vec![RealtimeEvent::Snapshot {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                output: output.as_array().unwrap().clone(),
                sequence: Some(1),
            }]
        );
        let done = envelope(
            KIND_CHAT_COMPLETION,
            json!({
                "done": true,
                "output": output,
                "title": "A Title",
                "usage": { "total_tokens": 3 },
            }),
        );
        assert_eq!(
            decode_envelope(&done, &mut tracker),
            vec![RealtimeEvent::Done {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                title: Some("A Title".into()),
                output: output.as_array().unwrap().clone(),
                usage: Some(json!({ "total_tokens": 3 })),
            }]
        );
        // done cleared the baseline: a fresh stream starts at 1 again.
        assert_eq!(
            decode_envelope(&delta(DELTA_OUTPUT_TEXT, 1), &mut tracker),
            vec![RealtimeEvent::Delta {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                delta: "He".into(),
                sequence: Some(1),
            }]
        );
    }

    #[test]
    fn done_normalizes_empty_title_and_missing_usage() {
        let mut tracker = SequenceTracker::default();
        let done = envelope(
            KIND_CHAT_COMPLETION,
            json!({ "done": true, "output": [], "title": "" }),
        );
        assert_eq!(
            decode_envelope(&done, &mut tracker),
            vec![RealtimeEvent::Done {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                title: None,
                output: vec![],
                usage: None,
            }]
        );
    }

    #[test]
    fn duplicate_events_are_dropped_across_kinds() {
        let mut tracker = SequenceTracker::default();
        assert_eq!(
            decode_envelope(&delta(DELTA_OUTPUT_TEXT, 1), &mut tracker).len(),
            1
        );
        // Same sequence via a snapshot → duplicate, dropped.
        let snapshot = envelope(KIND_CHAT_COMPLETION, json!({ "output": [], "sequence": 1 }));
        assert_eq!(decode_envelope(&snapshot, &mut tracker), []);
        // Replayed delta → dropped.
        assert_eq!(
            decode_envelope(&delta(DELTA_OUTPUT_TEXT, 1), &mut tracker),
            []
        );
    }

    #[test]
    fn gap_emits_resync_then_the_newer_event() {
        let mut tracker = SequenceTracker::default();
        let _ = decode_envelope(&delta(DELTA_OUTPUT_TEXT, 2), &mut tracker);
        let events = decode_envelope(&delta(DELTA_OUTPUT_TEXT, 5), &mut tracker);
        assert_eq!(
            events,
            vec![
                RealtimeEvent::Resync {
                    chat_id: "chat-1".into(),
                    message_id: "msg-1".into(),
                    last_sequence: Some(2),
                    got_sequence: 5,
                },
                RealtimeEvent::Delta {
                    chat_id: "chat-1".into(),
                    message_id: "msg-1".into(),
                    delta: "He".into(),
                    sequence: Some(5),
                },
            ]
        );
    }

    #[test]
    fn unsequenced_snapshot_resets_the_baseline() {
        let mut tracker = SequenceTracker::default();
        let _ = decode_envelope(&delta(DELTA_OUTPUT_TEXT, 7), &mut tracker);
        // Approval pause: output without sequence drops the baseline.
        let pause = envelope(KIND_CHAT_COMPLETION, json!({ "output": [] }));
        assert_eq!(
            decode_envelope(&pause, &mut tracker),
            vec![RealtimeEvent::Snapshot {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                output: vec![],
                sequence: None,
            }]
        );
        // Resumed stream at 1 is not a gap.
        let events = decode_envelope(&delta(DELTA_OUTPUT_TEXT, 1), &mut tracker);
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], RealtimeEvent::Delta { .. }));
    }

    #[test]
    fn internal_events_are_suppressed() {
        let mut tracker = SequenceTracker::default();
        let mut env = delta(DELTA_OUTPUT_TEXT, 1);
        env.internal = true;
        assert_eq!(decode_envelope(&env, &mut tracker), []);
        // Suppression must not consume the sequence either.
        let events = decode_envelope(&delta(DELTA_OUTPUT_TEXT, 1), &mut tracker);
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn decodes_source_status_error_title() {
        let mut tracker = SequenceTracker::default();
        let citation = json!({
            "source": { "name": "Doc", "url": "https://example.test/doc" },
            "document": ["Doc"],
            "metadata": [{ "source": "https://example.test/doc", "name": "Doc" }],
        });
        assert_eq!(
            decode_envelope(&envelope(KIND_SOURCE, citation.clone()), &mut tracker),
            vec![RealtimeEvent::Source {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                source: citation,
            }]
        );
        let status = json!({ "action": "tool", "description": "running", "done": false });
        assert_eq!(
            decode_envelope(&envelope(KIND_STATUS, status.clone()), &mut tracker),
            vec![RealtimeEvent::Status {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                status,
            }]
        );
        assert_eq!(
            decode_envelope(
                &envelope(
                    KIND_CHAT_MESSAGE_ERROR,
                    json!({ "error": { "content": "boom" }, "done": true }),
                ),
                &mut tracker,
            ),
            vec![RealtimeEvent::Error {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                message: "boom".into(),
            }]
        );
        // Object error content is stringified, never guessed.
        assert_eq!(
            decode_envelope(
                &envelope(
                    KIND_CHAT_MESSAGE_ERROR,
                    json!({ "error": { "content": { "detail": "bad" } } }),
                ),
                &mut tracker,
            ),
            vec![RealtimeEvent::Error {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                message: "{\"detail\":\"bad\"}".into(),
            }]
        );
        // chat:title data is a plain string on the wire.
        assert_eq!(
            decode_envelope(&envelope(KIND_CHAT_TITLE, json!("New Title")), &mut tracker),
            vec![RealtimeEvent::Title {
                chat_id: "chat-1".into(),
                title: "New Title".into(),
            }]
        );
    }

    #[test]
    fn done_with_error_emits_error_then_done() {
        let mut tracker = SequenceTracker::default();
        let env = envelope(
            KIND_CHAT_COMPLETION,
            json!({ "done": true, "output": [], "error": { "content": "provider down" } }),
        );
        let events = decode_envelope(&env, &mut tracker);
        assert!(
            matches!(events[0], RealtimeEvent::Error { ref message, .. } if message == "provider down")
        );
        assert!(matches!(events[1], RealtimeEvent::Done { .. }));
    }

    #[test]
    fn unknown_kinds_and_inner_types_surface_verbatim() {
        let mut tracker = SequenceTracker::default();
        let unknown = envelope("chat:active", json!({ "pending_approval": false }));
        assert_eq!(
            decode_envelope(&unknown, &mut tracker),
            vec![RealtimeEvent::Unrecognized {
                envelope: unknown.clone()
            }]
        );
        let unknown_inner = envelope(
            KIND_RESPONSE_COMPLETION,
            json!({ "type": "response.completed", "sequence": 1 }),
        );
        let events = decode_envelope(&unknown_inner, &mut tracker);
        assert!(matches!(events[0], RealtimeEvent::Unrecognized { .. }));
        // Malformed delta (no `delta` string) is not guessed.
        let malformed = envelope(
            KIND_RESPONSE_COMPLETION,
            json!({ "type": DELTA_OUTPUT_TEXT, "sequence": 2 }),
        );
        assert!(matches!(
            decode_envelope(&malformed, &mut tracker)[0],
            RealtimeEvent::Unrecognized { .. }
        ));
        // Non-string chat:title is not guessed either.
        let bad_title = envelope(KIND_CHAT_TITLE, json!({ "title": "x" }));
        assert!(matches!(
            decode_envelope(&bad_title, &mut tracker)[0],
            RealtimeEvent::Unrecognized { .. }
        ));
    }

    #[test]
    fn variant_envelopes_surface_verbatim_not_dropped() {
        // Regression: typing and data-only notices arrive on the same
        // `events` event name with fewer envelope keys. They must parse
        // (no silent ingest drop) and surface verbatim (rule 4).
        let mut tracker = SequenceTracker::default();
        // typing — no message_id (socket/main.py:1085-1096).
        let typing: EventEnvelope = serde_json::from_value(json!({
            "chat_id": "chat-1",
            "user_id": "user-1",
            "user": { "id": "user-1", "name": "Synthetic" },
            "shared": true,
            "data": { "type": "typing", "data": { "typing": true } }
        }))
        .unwrap();
        assert_eq!(
            decode_envelope(&typing, &mut tracker),
            vec![RealtimeEvent::Unrecognized {
                envelope: typing.clone()
            }]
        );
        // access:updated — data only, no ids (socket/main.py:696).
        let access: EventEnvelope =
            serde_json::from_value(json!({ "data": { "type": "access:updated" } })).unwrap();
        assert_eq!(
            decode_envelope(&access, &mut tracker),
            vec![RealtimeEvent::Unrecognized {
                envelope: access.clone()
            }]
        );
        // chat:children — chat_id, no message_id (utils/subagents.py:639).
        let children: EventEnvelope = serde_json::from_value(json!({
            "chat_id": "chat-1", "data": { "type": "chat:children" }
        }))
        .unwrap();
        assert_eq!(
            decode_envelope(&children, &mut tracker),
            vec![RealtimeEvent::Unrecognized {
                envelope: children.clone()
            }]
        );
    }

    #[test]
    fn message_kinds_missing_ids_surface_verbatim_and_never_fabricate() {
        let mut tracker = SequenceTracker::default();
        // A message-scoped kind without message_id is malformed: surface
        // verbatim, do not invent an id, do not consume the sequence.
        let mut no_message = delta(DELTA_OUTPUT_TEXT, 1);
        no_message.message_id = None;
        assert_eq!(
            decode_envelope(&no_message, &mut tracker),
            vec![RealtimeEvent::Unrecognized {
                envelope: no_message.clone()
            }]
        );
        let mut no_chat = envelope(KIND_CHAT_TITLE, json!("New Title"));
        no_chat.chat_id = None;
        assert_eq!(
            decode_envelope(&no_chat, &mut tracker),
            vec![RealtimeEvent::Unrecognized {
                envelope: no_chat.clone()
            }]
        );
        // The real stream is unaffected: sequence 1 still applies.
        let events = decode_envelope(&delta(DELTA_OUTPUT_TEXT, 1), &mut tracker);
        assert!(matches!(
            events[0],
            RealtimeEvent::Delta {
                sequence: Some(1),
                ..
            }
        ));
    }

    #[test]
    fn shared_chat_room_copies_decode_normally() {
        // Shared copies carry user_id + shared:true alongside both ids
        // (socket/main.py:1947-1958); decoding is identical to direct events.
        let mut tracker = SequenceTracker::default();
        let mut shared = delta(DELTA_OUTPUT_TEXT, 1);
        shared.user_id = Some("user-1".into());
        shared.shared = Some(true);
        assert_eq!(
            decode_envelope(&shared, &mut tracker),
            vec![RealtimeEvent::Delta {
                chat_id: "chat-1".into(),
                message_id: "msg-1".into(),
                delta: "He".into(),
                sequence: Some(1),
            }]
        );
    }

    // -- construction / stub behavior ---------------------------------------

    #[test]
    fn new_validates_urls_and_debug_redacts() {
        assert!(SocketIoRealtime::new("ws://x.test").is_err());
        assert!(SocketIoRealtime::new("not a url").is_err());
        let rt = SocketIoRealtime::new("https://rocket.test:8443/").unwrap();
        let debug = format!("{rt:?}");
        assert!(debug.contains("rocket.test"), "{debug}");
        assert!(!debug.contains("synthetic"), "{debug}");
        assert_eq!(rt.sid(), None);
    }

    #[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
    #[tokio::test]
    async fn stub_reports_not_implemented() {
        let rt = SocketIoRealtime::new("https://rocket.test:8443").unwrap();
        for err in [
            rt.connect(&session("synthetic-token")).await.unwrap_err(),
            rt.join_chat("c").await.unwrap_err(),
            rt.leave_chat("c").await.unwrap_err(),
            rt.rotate_token(&session("synthetic-token"))
                .await
                .unwrap_err(),
            rt.disconnect().await.unwrap_err(),
        ] {
            assert!(
                matches!(err, OwuiError::NotImplemented(ref m) if m.contains("realtime")),
                "{err:?}"
            );
        }
        assert!(rt.events().try_recv().is_err());
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
    #[tokio::test]
    async fn disconnected_operations_fail_cleanly() {
        let rt = SocketIoRealtime::new("https://rocket.test:8443").unwrap();
        assert!(matches!(
            rt.join_chat("c").await,
            Err(OwuiError::Network(_))
        ));
        assert!(matches!(
            rt.leave_chat("c").await,
            Err(OwuiError::Network(_))
        ));
        assert!(matches!(
            rt.rotate_token(&session("synthetic-token")).await,
            Err(OwuiError::Network(_))
        ));
        // Disconnect without a connection is a no-op success.
        rt.disconnect().await.unwrap();
        assert_eq!(rt.sid(), None);
        assert!(rt.events().try_recv().is_err());
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
    #[tokio::test]
    async fn connect_refused_maps_to_auth_error() {
        // Nothing listens on this port: the engine must surface a network
        // error (not panic, not hang past the connect timeout).
        let rt = SocketIoRealtime::with_config(
            "http://127.0.0.1:1",
            SocketIoConfig {
                connect_timeout: Duration::from_millis(500),
                reconnection_attempts: Some(1),
                ..SocketIoConfig::default()
            },
        )
        .unwrap();
        let err = rt.connect(&session("synthetic-token")).await.unwrap_err();
        assert!(matches!(err, OwuiError::Network(_)), "{err:?}");
        assert_eq!(rt.sid(), None);
    }
}
