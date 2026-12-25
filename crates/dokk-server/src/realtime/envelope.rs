//! `events` envelope builders mirroring the vendor per-emitter variants
//! (`docs/api/domains/realtime.json` x-dokk-events.envelope_variants).

use std::collections::BTreeMap;

pub use dokk_domain::realtime::envelope::{
    EventData, KIND_CHAT_COMPLETION, KIND_CHAT_MESSAGE_ERROR, KIND_RESPONSE_COMPLETION,
    KIND_SOURCE, KIND_STATUS,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

pub use dokk_domain::realtime::envelope::{
    EVENTS_CHAT_EVENT_NAME, EVENTS_EVENT_NAME, USER_JOIN_EVENT_NAME,
};

pub const KIND_TYPING: &str = "typing";
pub const KIND_CHAT_PRESENCE: &str = "chat:presence";
pub const KIND_CHAT_ACCESS: &str = "chat:access";
pub const KIND_CHAT_CHILDREN: &str = "chat:children";
pub const KIND_ACCESS_UPDATED: &str = "access:updated";
pub const KIND_NOTIFICATIONS_CHANGED: &str = "notifications:changed";
pub const KIND_NOTE_UPDATED: &str = "note:updated";
pub const KIND_CANVAS_ACCESS_UPDATED: &str = "canvas:access:updated";
pub const KIND_ARTIFACT_ACCESS_UPDATED: &str = "artifact:access:updated";

/// Kinds copied verbatim to the shared chat room (`socket/main.py:1919-1930`).
pub const SHARED_EVENT_KINDS: [&str; 11] = [
    "chat:messages",
    "chat:active",
    KIND_STATUS,
    KIND_SOURCE,
    "citation",
    "files",
    "embeds",
    KIND_CHAT_MESSAGE_ERROR,
    "chat:runs:cancel",
    "chat:message:follow_ups",
    KIND_RESPONSE_COMPLETION,
];

/// Keys kept in the shared `chat:completion` copy (`socket/main.py:1932-1945`).
pub const SHARED_COMPLETION_KEYS: [&str; 9] = [
    "done",
    "error",
    "usage",
    "finish_reason",
    "content",
    "selected_model_id",
    "sources",
    "output",
    "sequence",
];

/// `{id, name}` identity used by `typing.user` and `chat:presence.data.users`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresenceUser {
    pub id: Uuid,
    pub name: String,
}

impl PresenceUser {
    #[must_use]
    pub fn new(id: Uuid, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

/// Inner event payload `{type, data?}` — the only universal envelope key.
#[must_use]
pub fn event_data(kind: &str, data: Value) -> EventData {
    EventData {
        kind: kind.to_string(),
        data,
    }
}

/// Direct message envelope `{chat_id, message_id, internal?, data}`
/// (`socket/main.py:1903-1913`). `internal` is omitted (not false) for ordinary events.
#[must_use]
pub fn message_envelope(
    chat_id: &str,
    message_id: &str,
    internal: bool,
    data: &EventData,
) -> Value {
    let mut envelope = json!({
        "chat_id": chat_id,
        "message_id": message_id,
        "data": data,
    });
    if internal {
        if let Some(object) = envelope.as_object_mut() {
            object.insert("internal".into(), Value::Bool(true));
        }
    }
    envelope
}

/// Shared chat-room copy `{chat_id, message_id, user_id, shared: true, data}`
/// (`socket/main.py:1947-1958`).
#[must_use]
pub fn shared_message_envelope(
    chat_id: &str,
    message_id: &str,
    user_id: Uuid,
    data: &EventData,
) -> Value {
    json!({
        "chat_id": chat_id,
        "message_id": message_id,
        "user_id": user_id.to_string(),
        "shared": true,
        "data": data,
    })
}

/// Typing indicator `{chat_id, user_id, user: {id, name}, shared: true, data}`
/// (`socket/main.py:1085-1096`) — no `message_id`, no `internal`.
#[must_use]
pub fn typing_envelope(chat_id: &str, user: &PresenceUser, typing: bool) -> Value {
    json!({
        "chat_id": chat_id,
        "user_id": user.id.to_string(),
        "user": { "id": user.id.to_string(), "name": user.name },
        "shared": true,
        "data": { "type": KIND_TYPING, "data": { "typing": typing } },
    })
}

/// Chat presence `{chat_id, shared: true, data: {type: "chat:presence", data: {users}}}`
/// (`socket/main.py:265-301`). Users are de-duplicated, sorted by id.
#[must_use]
pub fn chat_presence_envelope(chat_id: &str, users: &[PresenceUser]) -> Value {
    let mut people: BTreeMap<Uuid, &PresenceUser> = BTreeMap::new();
    for user in users {
        people.entry(user.id).or_insert(user);
    }
    let sorted: Vec<&PresenceUser> = people.into_values().collect();
    json!({
        "chat_id": chat_id,
        "shared": true,
        "data": { "type": KIND_CHAT_PRESENCE, "data": { "users": sorted } },
    })
}

/// Chat access refresh `{chat_id, shared: true, data: {type: "chat:access", data: {}}}`
/// (`socket/main.py:847,915`).
#[must_use]
pub fn chat_access_envelope(chat_id: &str) -> Value {
    json!({
        "chat_id": chat_id,
        "shared": true,
        "data": { "type": KIND_CHAT_ACCESS, "data": {} },
    })
}

/// Subagent tree notice `{chat_id, data: {type: "chat:children"}}` (`utils/subagents.py:639`).
#[must_use]
pub fn chat_children_envelope(chat_id: &str) -> Value {
    json!({
        "chat_id": chat_id,
        "data": { "type": KIND_CHAT_CHILDREN },
    })
}

/// Data-only notice `{data: {type, data?}}` — `access:updated`, `notifications:changed`,
/// `note:updated`, `canvas:access:updated`, `artifact:access:updated` (`socket/main.py:696`).
#[must_use]
pub fn notice_envelope(kind: &str, data: Option<Value>) -> Value {
    let inner = match data {
        Some(data) => json!({ "type": kind, "data": data }),
        None => json!({ "type": kind }),
    };
    json!({ "data": inner })
}

/// `access:updated` data-only notice (`socket/main.py:696`).
#[must_use]
pub fn access_updated_envelope() -> Value {
    notice_envelope(KIND_ACCESS_UPDATED, None)
}

/// Shape a message event for the shared chat-room copy; `None` when the kind
/// is never shared (`socket/main.py:1916-1945`).
#[must_use]
pub fn shared_event(data: &EventData) -> Option<EventData> {
    let kind = data.kind.as_str();
    if SHARED_EVENT_KINDS.contains(&kind) {
        return Some(data.clone());
    }
    if kind == KIND_CHAT_COMPLETION {
        let filtered = data
            .data
            .as_object()
            .map(|object| {
                object
                    .iter()
                    .filter(|(key, _)| SHARED_COMPLETION_KEYS.contains(&key.as_str()))
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect::<serde_json::Map<_, _>>()
            })
            .unwrap_or_default();
        return Some(EventData {
            kind: data.kind.clone(),
            data: Value::Object(filtered),
        });
    }
    None
}
