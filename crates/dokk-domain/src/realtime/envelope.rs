//! Wire types for `/ws/socket.io` `events` envelopes — every key except `data` is optional (rule 2).
#![allow(missing_docs)]

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const REALTIME_CHANNEL_CAPACITY: usize = 1024;

/// Server→client stream event name.
pub const EVENTS_EVENT_NAME: &str = "events";
/// Client→server chat-room join/leave.
pub const EVENTS_CHAT_EVENT_NAME: &str = "events:chat";
/// Client→server token rotation.
pub const USER_JOIN_EVENT_NAME: &str = "user-join";

/// Delta-stream kind.
pub const KIND_RESPONSE_COMPLETION: &str = "response:completion";
/// Snapshot kind.
pub const KIND_CHAT_COMPLETION: &str = "chat:completion";
/// Citation kind.
pub const KIND_SOURCE: &str = "source";
/// Status kind.
pub const KIND_STATUS: &str = "status";
/// Stream-error kind.
pub const KIND_CHAT_MESSAGE_ERROR: &str = "chat:message:error";
/// Title kind.
pub const KIND_CHAT_TITLE: &str = "chat:title";

pub const DELTA_OUTPUT_TEXT: &str = "response.output_text.delta";
pub const DELTA_REASONING_TEXT: &str = "response.reasoning_text.delta";
pub const DELTA_FUNCTION_CALL_ARGUMENTS: &str = "response.function_call_arguments.delta";
pub const ITEM_ADDED: &str = "response.output_item.added";
pub const ITEM_DONE: &str = "response.output_item.done";

/// A vendor `events` envelope. Only `data` is universal; absent keys stay
/// absent so `Unrecognized` surfaces verbatim (rule 4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventEnvelope {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    /// `true` for internal/subagent events (rule 5).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub internal: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<bool>,
    /// Typed inner payload.
    pub data: EventData,
}

/// Inner `{type, data?}`. `data` absent → `Null` (rule 4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventData {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub data: Value,
}
