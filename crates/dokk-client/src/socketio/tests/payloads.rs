//! Payload spelling tests (R4 wire shapes; vendor citations in docs).

use super::*;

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
