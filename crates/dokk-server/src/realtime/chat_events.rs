//! `events:chat` join/leave payloads, room names, and chat read access.

use serde_json::Value;
use uuid::Uuid;

use crate::store::ChatStore;

/// Non-saved chat-id prefixes (`utils/chat_id.py:5-18`).
pub const NON_SAVED_CHAT_ID_PREFIXES: [&str; 4] = ["temporary:", "local:", "channel:", "folder:"];

/// Saved-chat predicate: non-empty and not a temporary/channel/folder id (`utils/chat_id.py:17-18`).
#[must_use]
pub fn is_saved_chat_id(chat_id: &str) -> bool {
    !chat_id.is_empty()
        && !NON_SAVED_CHAT_ID_PREFIXES
            .iter()
            .any(|prefix| chat_id.starts_with(prefix))
}

/// Parsed `events:chat` request (`socket/main.py:1064-1113`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatEvent {
    Join {
        chat_id: String,
    },
    Leave {
        chat_id: String,
    },
    /// `join`/`leave` with a missing or non-saved chat id — vendor acks `False`.
    Invalid,
    /// Not a join/leave type (typing, last_read_at, ...) — vendor returns no ack.
    Unsupported,
}

/// Parse `{chat_id, data: {type: "join"|"leave"}}` (contract `realtime.json` events:chat.payload).
#[must_use]
pub fn parse_chat_event(data: &Value) -> ChatEvent {
    let event_type = data
        .get("data")
        .and_then(|inner| inner.get("type"))
        .and_then(Value::as_str);
    let Some(event_type @ ("join" | "leave")) = event_type else {
        return ChatEvent::Unsupported;
    };
    let Some(chat_id) = data.get("chat_id").and_then(Value::as_str) else {
        return ChatEvent::Invalid;
    };
    if !is_saved_chat_id(chat_id) {
        return ChatEvent::Invalid;
    }
    if event_type == "join" {
        ChatEvent::Join {
            chat_id: chat_id.to_string(),
        }
    } else {
        ChatEvent::Leave {
            chat_id: chat_id.to_string(),
        }
    }
}

/// Outcome of an `events:chat` request before touching socket rooms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatDecision {
    Join {
        chat_id: String,
    },
    Leave {
        chat_id: String,
    },
    /// Ack `false` (invalid payload, or join without read access).
    Deny,
    /// No ack — event type outside this contract slice.
    Ignore,
}

/// Map a payload + chat access to a decision (`socket/main.py:1099-1113`).
pub async fn decide_chat_event(chats: &dyn ChatStore, user_id: Uuid, data: &Value) -> ChatDecision {
    match parse_chat_event(data) {
        ChatEvent::Join { chat_id } => {
            if can_read_chat(chats, user_id, &chat_id).await {
                ChatDecision::Join { chat_id }
            } else {
                ChatDecision::Deny
            }
        }
        ChatEvent::Leave { chat_id } => ChatDecision::Leave { chat_id },
        ChatEvent::Invalid => ChatDecision::Deny,
        ChatEvent::Unsupported => ChatDecision::Ignore,
    }
}

/// Chat read access for joining a room. Vendor `Chats.has_chat_access`
/// (`socket/main.py:1108-1109`); Wave B chats are owner-only until access grants land.
pub async fn can_read_chat(chats: &dyn ChatStore, user_id: Uuid, chat_id: &str) -> bool {
    let Ok(id) = chat_id.parse::<Uuid>() else {
        return false;
    };
    matches!(chats.get_chat(id).await, Ok(Some(chat)) if chat.user_id == user_id)
}

/// Shared chat-room name.
#[must_use]
pub fn chat_room(chat_id: &str) -> String {
    format!("chat:{chat_id}")
}

/// Private user-room name.
#[must_use]
pub fn user_room(user_id: Uuid) -> String {
    format!("user:{user_id}")
}
