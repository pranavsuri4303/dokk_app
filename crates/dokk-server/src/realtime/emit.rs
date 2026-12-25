//! Trait-driven emission helpers: the vendor `get_event_emitter` contract on top
//! of [`RealtimeHandle`] (`socket/main.py:1866-1958`).

use serde_json::{json, Value};
use uuid::Uuid;

use crate::error::ServerError;
use crate::realtime::chat_events::is_saved_chat_id;
use crate::realtime::envelope::{
    chat_children_envelope, event_data, message_envelope, notice_envelope, shared_event,
    shared_message_envelope, EventData, KIND_CHAT_COMPLETION, KIND_RESPONSE_COMPLETION,
};
use crate::store::realtime::{RealtimeHandle, EVENTS_EVENT_NAME};

/// Message-scoped emission target (vendor `request_info`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageEventTarget {
    pub user_id: Uuid,
    pub chat_id: String,
    pub message_id: String,
    pub internal: bool,
}

impl MessageEventTarget {
    #[must_use]
    pub fn new(user_id: Uuid, chat_id: impl Into<String>, message_id: impl Into<String>) -> Self {
        Self {
            user_id,
            chat_id: chat_id.into(),
            message_id: message_id.into(),
            internal: false,
        }
    }

    /// Mark the event internal/subagent: user-room only, flagged `internal: true`.
    #[must_use]
    pub fn internal(mut self, internal: bool) -> Self {
        self.internal = internal;
        self
    }
}

/// Emit one message-scoped event: direct `user:{id}` copy (unless `chat:messages`),
/// plus the shared `chat:{id}` copy for shareable kinds when not internal and the
/// chat is saved (`socket/main.py:1902-1958`).
///
/// # Errors
///
/// Propagates [`RealtimeHandle`] send failures.
pub async fn emit_message_event(
    handle: &dyn RealtimeHandle,
    target: &MessageEventTarget,
    data: EventData,
    requester_sid: Option<&str>,
) -> Result<(), ServerError> {
    if data.kind != "chat:messages" {
        let envelope =
            message_envelope(&target.chat_id, &target.message_id, target.internal, &data);
        handle
            .send_to_user(target.user_id, EVENTS_EVENT_NAME, envelope)
            .await?;
    }
    if !target.internal && is_saved_chat_id(&target.chat_id) {
        if let Some(shared) = shared_event(&data) {
            let envelope = shared_message_envelope(
                &target.chat_id,
                &target.message_id,
                target.user_id,
                &shared,
            );
            handle
                .send_to_chat(&target.chat_id, EVENTS_EVENT_NAME, envelope, requester_sid)
                .await?;
        }
    }
    Ok(())
}

/// `response:completion` event whose inner data carries the next sequence number
/// (`middleware.py:5390-5391,5454-5458`).
#[must_use]
pub fn response_completion_event(
    handle: &dyn RealtimeHandle,
    chat_id: &str,
    message_id: &str,
    mut inner: Value,
) -> EventData {
    let sequence = handle.next_sequence(chat_id, message_id);
    if let Some(object) = inner.as_object_mut() {
        object.insert("sequence".into(), json!(sequence));
    }
    event_data(KIND_RESPONSE_COMPLETION, inner)
}

/// `chat:completion` output snapshot with the next sequence number
/// (`middleware.py:5187-5199`).
#[must_use]
pub fn completion_snapshot_event(
    handle: &dyn RealtimeHandle,
    chat_id: &str,
    message_id: &str,
    output: &Value,
) -> EventData {
    let sequence = handle.next_sequence(chat_id, message_id);
    event_data(
        KIND_CHAT_COMPLETION,
        json!({ "output": output, "sequence": sequence }),
    )
}

/// Terminal `chat:completion` (`done: true`). Carries no sequence and clears the
/// message baseline (`middleware.py:7073-7080`; contract `sequence_semantics`).
#[must_use]
pub fn completion_done_event(
    handle: &dyn RealtimeHandle,
    chat_id: &str,
    message_id: &str,
    output: &Value,
    title: &str,
    usage: Option<Value>,
) -> EventData {
    handle.clear_sequence(chat_id, message_id);
    let mut body = json!({ "done": true, "output": output, "title": title });
    if let (Some(usage), Some(object)) = (usage, body.as_object_mut()) {
        object.insert("usage".into(), usage);
    }
    event_data(KIND_CHAT_COMPLETION, body)
}

/// `chat:children` to the user's room (`utils/subagents.py:639`).
///
/// # Errors
///
/// Propagates [`RealtimeHandle`] send failures.
pub async fn emit_chat_children(
    handle: &dyn RealtimeHandle,
    user_id: Uuid,
    chat_id: &str,
) -> Result<(), ServerError> {
    handle
        .send_to_user(user_id, EVENTS_EVENT_NAME, chat_children_envelope(chat_id))
        .await
}

/// Data-only notice to a user room (`notifications:changed`, `access:updated`, ...).
///
/// # Errors
///
/// Propagates [`RealtimeHandle`] send failures.
pub async fn emit_user_notice(
    handle: &dyn RealtimeHandle,
    user_id: Uuid,
    kind: &str,
    data: Option<Value>,
) -> Result<(), ServerError> {
    handle
        .send_to_user(user_id, EVENTS_EVENT_NAME, notice_envelope(kind, data))
        .await
}
