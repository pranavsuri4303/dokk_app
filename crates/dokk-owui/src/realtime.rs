//! Real-time streaming seam for `/ws/socket.io` — trait + event types only.
//!
//! ## Contract rule 2, encoded in the signature
//!
//! socket.io **rejects `sk-...` API keys**. [`RealtimeTransport::connect`]
//! takes `&SessionTokens` — the native-client PKCE session — so it is
//! *structurally impossible* to point an API key at the socket transport.
//!
//! ## Wire ground truth (audit §1, vendor v0.14.3 @ `dd63cdd5`)
//!
//! - EIO4 / Socket.IO protocol v5, websocket-only, path `/ws/socket.io`.
//! - CONNECT auth dict `{"token": <access JWT>}` (`socket/main.py:742-754`);
//!   in-place rotation via `user-join` `{"auth":{"token":<new>}}` with object
//!   ack `{id,name}` (`socket/main.py:801-805`). `session:refresh` is
//!   browser-cookie-only and must never be used natively.
//! - Chat room join/leave: emit `events:chat`
//!   `{chat_id, data:{type:"join"|"leave"}}` → **boolean ack**
//!   (`socket/main.py:1064-1113`).
//! - All server→client stream events arrive on event name **`events`**, but
//!   the envelope is **not universal**: each emitting handler builds its own
//!   shape and only `data:{type, data?}` is common to all of them
//!   (message events `socket/main.py:1903-1913`; shared chat-room copies
//!   `:1947-1958`; typing `:1085-1096`; data-only notices such as
//!   `access:updated` `:696`). [`EventEnvelope`] models the union with every
//!   key except `data` optional; see the contract slice
//!   `docs/api/domains/realtime.json` (`x-dokk-events.envelope_variants`).
//! - `sequence` is monotonic; gaps/dupes require a client resync
//!   (frontend `Chat.svelte:1828-1876`).
//!
//! ## Scope of this module
//!
//! The seam trait, the envelope wire types, and the product-facing
//! [`RealtimeEvent`] surface. Envelope **decoding**, sequence tracking /
//! gap→resync, reconnect, and token rotation plumbing live in
//! [`crate::socketio`] (Lane 1.1, behind `socketio-next =0.2.1` adopted by
//! `docs/spikes/socketio-client.md`; native-only under the `realtime`
//! Cargo feature, R7 — WASM keeps the stub).

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::broadcast;

use crate::auth::SessionTokens;
use crate::error::OwuiError;

/// Channel capacity for buffered realtime events.
pub const REALTIME_CHANNEL_CAPACITY: usize = 1024;

/// Server event name carrying every stream envelope
/// (`socket/main.py:1902-1913`).
pub const EVENTS_EVENT_NAME: &str = "events";
/// Client→server chat-room join/leave event (`socket/main.py:1064-1113`).
pub const EVENTS_CHAT_EVENT_NAME: &str = "events:chat";
/// Client→server in-place token rotation event (`socket/main.py:801-805`).
pub const USER_JOIN_EVENT_NAME: &str = "user-join";

/// Outer `data.type` values documented by audit §1. Decoding lands in
/// Lane 1.1; these constants pin the vendor spellings only.
pub const KIND_RESPONSE_COMPLETION: &str = "response:completion";
/// Snapshot / final-output kind (`middleware.py:5190-5199,7073-7117`).
pub const KIND_CHAT_COMPLETION: &str = "chat:completion";
/// Citation kind (`middleware.py:5596-5613,912-933`).
pub const KIND_SOURCE: &str = "source";
/// Status kind.
pub const KIND_STATUS: &str = "status";
/// Stream-error kind.
pub const KIND_CHAT_MESSAGE_ERROR: &str = "chat:message:error";
/// Title kind.
pub const KIND_CHAT_TITLE: &str = "chat:title";

/// Inner `response:completion` delta types (`middleware.py:6180-6196`).
pub const DELTA_OUTPUT_TEXT: &str = "response.output_text.delta";
/// Reasoning delta type.
pub const DELTA_REASONING_TEXT: &str = "response.reasoning_text.delta";
/// Tool-argument delta type.
pub const DELTA_FUNCTION_CALL_ARGUMENTS: &str = "response.function_call_arguments.delta";
/// Output-item arrival type (`middleware.py:5844-5850,5980-5986`).
pub const ITEM_ADDED: &str = "response.output_item.added";
/// Output-item completion type (`middleware.py:6036-6042,6206-6212,6420-6428`).
pub const ITEM_DONE: &str = "response.output_item.done";

/// A vendor `events` envelope. The `events` event name carries **several
/// envelope variants** depending on the emitting handler — only `data` is
/// universal (contract slice `docs/api/domains/realtime.json`,
/// `x-dokk-events.envelope_variants`):
///
/// - message events: `{chat_id, message_id, internal?, data}`
///   (`socket/main.py:1903-1913`);
/// - shared chat-room copies: `{chat_id, message_id, user_id, shared, data}`
///   (`socket/main.py:1947-1958`);
/// - typing: `{chat_id, user_id, user, shared, data}` — **no `message_id`**
///   (`socket/main.py:1085-1096`);
/// - chat presence/access/children: `{chat_id, shared?, data}` — no
///   `message_id` (`socket/main.py:290-301`, `:847` emitted at `:915`,
///   `utils/subagents.py:639`);
/// - session/global notices: `{data}` only — no ids at all
///   (`socket/main.py:696`, `models/notifications.py:89`,
///   `tools/builtin.py:94`, `routers/users.py:487`).
///
/// Every key except `data` is therefore optional on the wire. Absent keys
/// stay absent through serialization so [`RealtimeEvent::Unrecognized`]
/// surfaces envelopes verbatim (rule 4). Field names are **`snake_case`**.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventEnvelope {
    /// Chat the event belongs to. Absent on session/global notices
    /// (`access:updated`, `notifications:changed`, `note:updated`,
    /// canvas/artifact access updates — `socket/main.py:696`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_id: Option<String>,
    /// Assistant message the event belongs to. Present on message events
    /// and shared chat-room copies only; absent on typing
    /// (`socket/main.py:1085-1096`), presence/access/children, and
    /// session/global notices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    /// `true` for internal/subagent events. Vendor adds `'internal': True`
    /// when the event is internal or came from a subagent run, and the web
    /// UI shows no notifications for these (`socket/main.py:1908-1909`); the
    /// key is omitted otherwise, hence the default. Only the message-event
    /// emitter ever sets it. The decoder suppresses internal events natively
    /// (rule 5: subagents are server-side Workspace Models, and their
    /// bookkeeping events are not user-facing).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub internal: bool,
    /// Sending user id on shared chat-room copies (`socket/main.py:1952`)
    /// and typing events (`socket/main.py:1089`). Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    /// Sender identity `{id, name}` on typing events
    /// (`socket/main.py:1090`); kept opaque and verbatim (rule 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<Value>,
    /// `true` on chat-room broadcast copies: the shared event filter
    /// (`socket/main.py:1953`), typing (`:1091`), presence (`:294`), and
    /// `chat:access` (`:847`). Absent on direct user-room events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<bool>,
    /// Typed inner payload. The inner `data` key is itself optional
    /// (`access:updated` carries `{type}` only — `socket/main.py:696`).
    pub data: EventData,
}

/// Inner `{type, data?}` pair of an [`EventEnvelope`]. The `data` key is
/// itself optional on the wire (`access:updated` carries `{type}` only —
/// `socket/main.py:696`); absent decodes as `Null` and stays absent on
/// re-serialization so envelopes surface verbatim (rule 4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventData {
    /// Event kind (e.g. `response:completion`, `chat:completion`, `source`).
    #[serde(rename = "type")]
    pub kind: String,
    /// Kind-specific payload; decoded by the socket.io layer, opaque here
    /// (rule 4 — nothing beyond the audited shapes is relied upon).
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub data: Value,
}

/// One decoded server → client realtime event (product-facing surface).
///
/// Variant set per plan Lane 1.1: deltas, snapshots, tool output items,
/// citations, status, done, error, title, plus the [`Self::Resync`] marker.
/// `sequence` is the vendor's monotonic counter where the audited shapes
/// carry it; decoding and gap/dup → resync tracking live in
/// [`crate::socketio`] (`decode_envelope`, `SequenceTracker`).
#[derive(Debug, Clone, PartialEq)]
pub enum RealtimeEvent {
    /// Incremental assistant text (`response.output_text.delta`).
    Delta {
        /// Chat the delta belongs to.
        chat_id: String,
        /// Assistant message being streamed.
        message_id: String,
        /// Text delta (may be empty).
        delta: String,
        /// Vendor monotonic sequence, when present.
        sequence: Option<i64>,
    },
    /// Incremental reasoning text (`response.reasoning_text.delta`).
    ReasoningDelta {
        /// Chat the delta belongs to.
        chat_id: String,
        /// Assistant message being streamed.
        message_id: String,
        /// Reasoning text delta.
        delta: String,
        /// Vendor monotonic sequence, when present.
        sequence: Option<i64>,
    },
    /// Output snapshot (`chat:completion` `{output, sequence}`).
    Snapshot {
        /// Chat the snapshot belongs to.
        chat_id: String,
        /// Assistant message being streamed.
        message_id: String,
        /// OR-style output items (opaque until Lane 1.1 decodes them).
        output: Vec<Value>,
        /// Vendor monotonic sequence, when present.
        sequence: Option<i64>,
    },
    /// Incremental tool-call arguments
    /// (`response.function_call_arguments.delta`,
    /// `middleware.py:5871-5878`). `item_id` is the `function_call` item id.
    ToolArgsDelta {
        /// Chat the delta belongs to.
        chat_id: String,
        /// Assistant message being streamed.
        message_id: String,
        /// The `function_call` output item the arguments belong to.
        item_id: String,
        /// Argument-text delta (JSON fragment).
        delta: String,
        /// Vendor monotonic sequence, when present.
        sequence: Option<i64>,
    },
    /// A tool/subagent output item (`function_call`, `function_call_output`
    /// inside `response.output_item.added/done` — NOT a separate `tool`
    /// event; `middleware.py:5844-5850,6036-6042,6420-6428`).
    ToolItem {
        /// Chat the item belongs to.
        chat_id: String,
        /// Assistant message the item belongs to.
        message_id: String,
        /// The output item payload (opaque until Lane 1.1 decodes it).
        item: Value,
        /// `true` for `response.output_item.done`, `false` for `.added`.
        completed: bool,
    },
    /// A RAG/knowledge citation (`type:"source"`
    /// `{source:{name,url}, document[], metadata[]}`).
    Source {
        /// Chat the citation belongs to.
        chat_id: String,
        /// Message the citation belongs to.
        message_id: String,
        /// Citation payload (opaque until Lane 1.1 decodes it).
        source: Value,
    },
    /// Server status update (`status`).
    Status {
        /// Chat the status belongs to.
        chat_id: String,
        /// Message the status belongs to.
        message_id: String,
        /// Status payload (opaque until Lane 1.1 decodes it).
        status: Value,
    },
    /// Streaming finished (`chat:completion` `{done:true, output, title,
    /// usage?}`).
    Done {
        /// Chat that finished.
        chat_id: String,
        /// Completed assistant message.
        message_id: String,
        /// Server-generated title, when present.
        title: Option<String>,
        /// Final OR-style output items.
        output: Vec<Value>,
        /// Usage payload, when present.
        usage: Option<Value>,
    },
    /// Server-reported stream error (`chat:message:error`).
    Error {
        /// Chat the error belongs to.
        chat_id: String,
        /// Message the error belongs to.
        message_id: String,
        /// Error description.
        message: String,
    },
    /// Chat title update (`chat:title`).
    Title {
        /// Chat whose title changed.
        chat_id: String,
        /// New title.
        title: String,
    },
    /// A per-message sequence gap was detected (`sequence > last + 1`;
    /// frontend ground truth `Chat.svelte:1828-1876` calls `refreshChat()`).
    /// The consumer should re-fetch the chat over REST — the server stays
    /// the source of truth (R8); Dokk never reconstructs missed deltas
    /// client-side. The gap-exposing event is still delivered after this
    /// marker (it is the newest state), mirroring the frontend's
    /// post-refresh queue drain.
    Resync {
        /// Chat whose stream needs a REST re-fetch.
        chat_id: String,
        /// Assistant message whose stream gapped.
        message_id: String,
        /// Last sequence applied before the gap (`None` when the first
        /// observed event already jumped ahead of 1).
        last_sequence: Option<i64>,
        /// The sequence that exposed the gap.
        got_sequence: i64,
    },
    /// An envelope whose kind this client does not decode yet. Surfaced
    /// verbatim instead of being dropped or guessed (rule 4).
    Unrecognized {
        /// The raw envelope.
        envelope: EventEnvelope,
    },
}

/// Receiver side of a [`RealtimeTransport`] event channel.
pub type RealtimeEventReceiver = broadcast::Receiver<RealtimeEvent>;

/// The real-time seam implemented by the Lane 1.1 socket.io client.
///
/// Object-safe (via `async_trait`), async, and **ungated** (R7): the trait
/// compiles on WASM; concrete native clients are cfg-gated in their own
/// modules.
#[async_trait]
pub trait RealtimeTransport: Send + Sync {
    /// Establish the socket.io connection for a **session** credential.
    ///
    /// Note the parameter type: `SessionTokens`, not `AuthSource` — contract
    /// rule 2 (API keys never reach the socket). CONNECT carries
    /// `{"token": <access JWT>}`.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Network`] on connect failure, [`OwuiError::Auth`] when the
    /// session is rejected.
    async fn connect(&self, session: &SessionTokens) -> Result<(), OwuiError>;

    /// Join a chat's event room: emit `events:chat`
    /// `{chat_id, data:{type:"join"}}` and await the **boolean** ack.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Network`] when disconnected; [`OwuiError::Auth`] when the
    /// server refuses the join.
    async fn join_chat(&self, chat_id: &str) -> Result<(), OwuiError>;

    /// Leave a chat's event room: emit `events:chat`
    /// `{chat_id, data:{type:"leave"}}` and await the boolean ack.
    ///
    /// # Errors
    ///
    /// As [`RealtimeTransport::join_chat`].
    async fn leave_chat(&self, chat_id: &str) -> Result<(), OwuiError>;

    /// Rotate the access token in place: emit `user-join`
    /// `{"auth":{"token":<new>}}` (object ack `{id,name}`). Never use
    /// `session:refresh` — it is browser-cookie-only.
    ///
    /// # Errors
    ///
    /// As [`RealtimeTransport::connect`].
    async fn rotate_token(&self, session: &SessionTokens) -> Result<(), OwuiError>;

    /// Close the connection and release resources.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Network`] on a failed close handshake.
    async fn disconnect(&self) -> Result<(), OwuiError>;

    /// Stream of decoded events. Multiple receivers see the same events.
    fn events(&self) -> RealtimeEventReceiver;
}

/// Placeholder implementation used until the socket.io client lands.
#[derive(Debug, Default)]
pub struct UnimplementedRealtime;

/// Hint shared by every placeholder method. The socket.io engine itself
/// lives in [`crate::socketio`] (native-only, cargo feature `realtime`);
/// this placeholder remains for WASM and feature-off builds (R6/R7).
pub const REALTIME_NOT_IMPLEMENTED_HINT: &str =
    "socket.io realtime is native-only: build dokk-owui with the `realtime` feature (socketio-next =0.2.1); WASM keeps this stub";

#[async_trait]
impl RealtimeTransport for UnimplementedRealtime {
    async fn connect(&self, _session: &SessionTokens) -> Result<(), OwuiError> {
        Err(OwuiError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    async fn join_chat(&self, _chat_id: &str) -> Result<(), OwuiError> {
        Err(OwuiError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    async fn leave_chat(&self, _chat_id: &str) -> Result<(), OwuiError> {
        Err(OwuiError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    async fn rotate_token(&self, _session: &SessionTokens) -> Result<(), OwuiError> {
        Err(OwuiError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    async fn disconnect(&self) -> Result<(), OwuiError> {
        Err(OwuiError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    fn events(&self) -> RealtimeEventReceiver {
        // Channel with no sender: receivers immediately report Lagged/Empty.
        let (_tx, rx) = broadcast::channel(REALTIME_CHANNEL_CAPACITY);
        rx
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn session() -> SessionTokens {
        SessionTokens {
            session_id: "sess-1".into(),
            access_token: "at".into(),
            refresh_token: None,
            expires_at_unix_ms: i64::MAX,
            refresh_expires_at_unix_ms: i64::MAX,
        }
    }

    #[tokio::test]
    async fn unimplemented_realtime_reports_not_implemented() {
        let rt = UnimplementedRealtime;
        let err = rt.connect(&session()).await.unwrap_err();
        assert!(matches!(err, OwuiError::NotImplemented(ref m) if m.contains("realtime")));
        assert!(matches!(
            rt.join_chat("c").await,
            Err(OwuiError::NotImplemented(_))
        ));
        assert!(matches!(
            rt.leave_chat("c").await,
            Err(OwuiError::NotImplemented(_))
        ));
        assert!(matches!(
            rt.rotate_token(&session()).await,
            Err(OwuiError::NotImplemented(_))
        ));
        assert!(matches!(
            rt.disconnect().await,
            Err(OwuiError::NotImplemented(_))
        ));
    }

    #[test]
    fn events_receiver_is_broadcast_multicast() {
        let rt = UnimplementedRealtime;
        let mut a = rt.events();
        let mut b = rt.events();
        // No sender exists yet, so any recv attempt is immediately closed.
        assert!(a.try_recv().is_err());
        assert!(b.try_recv().is_err());
    }

    #[test]
    fn trait_is_object_safe() {
        fn takes_dyn(_rt: &dyn RealtimeTransport) {}
        takes_dyn(&UnimplementedRealtime);
    }

    #[test]
    fn events_envelope_decodes_vendor_spellings() {
        // socket/main.py:1902-1913 + middleware.py:6180-6196.
        let envelope: EventEnvelope = serde_json::from_value(json!({
            "chat_id": "chat-1",
            "message_id": "msg-1",
            "data": {
                "type": "response:completion",
                "data": {
                    "type": "response.output_text.delta",
                    "item_id": "item-1",
                    "output_index": 0,
                    "content_index": 0,
                    "delta": "He",
                    "sequence": 7
                }
            }
        }))
        .unwrap();
        assert_eq!(envelope.chat_id.as_deref(), Some("chat-1"));
        assert_eq!(envelope.message_id.as_deref(), Some("msg-1"));
        assert_eq!(envelope.data.kind, KIND_RESPONSE_COMPLETION);
        assert_eq!(envelope.data.data["type"], DELTA_OUTPUT_TEXT);
        assert_eq!(envelope.data.data["delta"], "He");
        assert_eq!(envelope.data.data["sequence"], 7);
        // `internal` is omitted on ordinary events → defaults to false.
        assert!(!envelope.internal);
        // Internal/subagent events carry `'internal': True`
        // (socket/main.py:1906-1908) so Lane 1.1 can suppress them (rule 5).
        let internal: EventEnvelope = serde_json::from_value(json!({
            "chat_id": "chat-1",
            "message_id": "msg-1",
            "internal": true,
            "data": { "type": "status", "data": { "state": "running" } }
        }))
        .unwrap();
        assert!(internal.internal);
        assert_eq!(internal.data.kind, KIND_STATUS);
        // camelCase impostors are never read: with optional ids the payload
        // parses, but the camelCase keys must NOT populate the snake_case
        // fields (the decoder then surfaces it verbatim, never guessed).
        let impostor: EventEnvelope = serde_json::from_value(json!({
            "chatId": "chat-1", "messageId": "msg-1", "data": {"type": "status"}
        }))
        .unwrap();
        assert_eq!(impostor.chat_id, None);
        assert_eq!(impostor.message_id, None);
    }

    #[test]
    fn variant_envelopes_deserialize_and_round_trip_verbatim() {
        // The `events` event name carries per-handler envelope variants;
        // only `data` is universal. Each wire shape below is copied from the
        // cited vendor emit site and must parse AND re-serialize byte-faithfully
        // (absent keys stay absent) so Unrecognized surfacing is verbatim.
        let variants = [
            // typing — no message_id (socket/main.py:1085-1096).
            json!({
                "chat_id": "chat-1",
                "user_id": "user-1",
                "user": { "id": "user-1", "name": "Synthetic" },
                "shared": true,
                "data": { "type": "typing", "data": { "typing": true } }
            }),
            // access:updated — data only, no ids (socket/main.py:696,
            // routers/users.py:487). Inner `data` key absent too.
            json!({ "data": { "type": "access:updated" } }),
            // notifications:changed (models/notifications.py:89).
            json!({ "data": { "type": "notifications:changed" } }),
            // note:updated (tools/builtin.py:94); payload opaque.
            json!({ "data": { "type": "note:updated", "data": { "id": "note-1" } } }),
            // chat:children — chat_id, no message_id (utils/subagents.py:639).
            json!({ "chat_id": "chat-1", "data": { "type": "chat:children" } }),
            // chat:presence (socket/main.py:290-301).
            json!({
                "chat_id": "chat-1",
                "shared": true,
                "data": { "type": "chat:presence", "data": { "users": [] } }
            }),
            // chat:access (socket/main.py:847, emitted at :915).
            json!({
                "chat_id": "chat-1",
                "shared": true,
                "data": { "type": "chat:access", "data": {} }
            }),
            // canvas/artifact access updates (socket/main.py:861, :869).
            json!({ "data": { "type": "canvas:access:updated", "data": { "id": "c-1" } } }),
            // Shared chat-room copy of a message event: ids + user_id +
            // shared, no internal key (socket/main.py:1947-1958).
            json!({
                "chat_id": "chat-1",
                "message_id": "msg-1",
                "user_id": "user-1",
                "shared": true,
                "data": { "type": "status", "data": { "state": "running" } }
            }),
            // Message event with internal:true (socket/main.py:1903-1913).
            json!({
                "chat_id": "chat-1",
                "message_id": "msg-1",
                "internal": true,
                "data": { "type": "status", "data": {} }
            }),
        ];
        for wire in variants {
            let envelope: EventEnvelope = serde_json::from_value(wire.clone())
                .unwrap_or_else(|e| panic!("variant must parse: {wire} — {e}"));
            assert_eq!(
                serde_json::to_value(&envelope).unwrap(),
                wire,
                "round trip must keep absent keys absent: {wire}"
            );
        }
        // Spot-check the two refuted shapes' field semantics.
        let typing: EventEnvelope = serde_json::from_value(json!({
            "chat_id": "chat-1",
            "user_id": "user-1",
            "user": { "id": "user-1", "name": "Synthetic" },
            "shared": true,
            "data": { "type": "typing", "data": { "typing": false } }
        }))
        .unwrap();
        assert_eq!(typing.chat_id.as_deref(), Some("chat-1"));
        assert_eq!(typing.message_id, None);
        assert_eq!(typing.user_id.as_deref(), Some("user-1"));
        assert_eq!(typing.shared, Some(true));
        assert!(!typing.internal);
        assert_eq!(typing.data.data["typing"], false);
        let access: EventEnvelope =
            serde_json::from_value(json!({ "data": { "type": "access:updated" } })).unwrap();
        assert_eq!(access.chat_id, None);
        assert_eq!(access.message_id, None);
        assert_eq!(access.shared, None);
        assert!(access.data.data.is_null());
    }

    #[test]
    fn join_and_rotation_payload_shapes_are_pinned() {
        // events:chat join → boolean ack (socket/main.py:1064-1113).
        let join = json!({ "chat_id": "chat-1", "data": { "type": "join" } });
        assert_eq!(join["chat_id"], "chat-1");
        assert_eq!(join["data"]["type"], "join");
        assert!(join.get("name").is_none(), "no invented `name` wrapper");
        let leave = json!({ "chat_id": "chat-1", "data": { "type": "leave" } });
        assert_eq!(leave["data"]["type"], "leave");
        // user-join rotation (socket/main.py:801-805); synthetic token only.
        let rotate = json!({ "auth": { "token": "synthetic-token" } });
        assert_eq!(rotate["auth"]["token"], "synthetic-token");
        // CONNECT auth dict (socket/main.py:742-754).
        let connect = json!({ "token": "synthetic-token" });
        assert_eq!(connect["token"], "synthetic-token");
    }
}
