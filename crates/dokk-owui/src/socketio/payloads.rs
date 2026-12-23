//! Wire payload builders — exact spellings per the realtime contract slice.

use serde_json::{json, Value};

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
