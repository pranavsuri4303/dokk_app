//! Wire types for `/ws/socket.io` `events` envelopes (contract rule 2).
//!
//! ## Wire ground truth (audit §1, vendor v0.14.3 @ `dd63cdd5`)
//!
//! - EIO4 / Socket.IO protocol v5, websocket-only, path `/ws/socket.io`.
//! - Every server→client stream event arrives on event name **`events`**, but
//!   the envelope is **not universal**: each emitting handler builds its own
//!   shape and only `data:{type, data?}` is common to all of them
//!   (message events `socket/main.py:1903-1913`; shared chat-room copies
//!   `:1947-1958`; typing `:1085-1096`; data-only notices such as
//!   `access:updated` `:696`). [`EventEnvelope`] models the union with every
//!   key except `data` optional; see the contract slice
//!   `docs/api/domains/realtime.json` (`x-dokk-events.envelope_variants`).
//! - `sequence` is monotonic; gaps/dupes require a client resync
//!   (frontend `Chat.svelte:1828-1876`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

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
/// stay absent through serialization so [`super::RealtimeEvent::Unrecognized`]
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
