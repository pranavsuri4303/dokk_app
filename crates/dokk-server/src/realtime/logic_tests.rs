//! Pure handler-logic tests: `events:chat` parsing/decisions, envelope wire shapes,
//! and the sid identity/presence registry.

use serde_json::json;
use uuid::Uuid;

use super::chat_events::{
    can_read_chat, chat_room, decide_chat_event, is_saved_chat_id, parse_chat_event, user_room,
    ChatDecision, ChatEvent,
};
use super::envelope::{
    access_updated_envelope, chat_access_envelope, chat_children_envelope, chat_presence_envelope,
    event_data, message_envelope, notice_envelope, shared_event, shared_message_envelope,
    typing_envelope, PresenceUser, KIND_ACCESS_UPDATED, KIND_ARTIFACT_ACCESS_UPDATED,
    KIND_CANVAS_ACCESS_UPDATED, KIND_CHAT_ACCESS, KIND_CHAT_CHILDREN, KIND_CHAT_PRESENCE,
    KIND_NOTE_UPDATED, KIND_NOTIFICATIONS_CHANGED, KIND_TYPING,
};
use super::state::SocketSessions;
use super::test_support::TestRealtime;
use crate::realtime::auth::SocketIdentity;

fn saved() -> String {
    Uuid::now_v7().to_string()
}

#[test]
fn is_saved_chat_id_rejects_non_saved_prefixes() {
    assert!(is_saved_chat_id(&saved()));
    assert!(!is_saved_chat_id(""));
    assert!(!is_saved_chat_id("temporary:abc"));
    assert!(!is_saved_chat_id("local:abc"));
    assert!(!is_saved_chat_id("channel:abc"));
    assert!(!is_saved_chat_id("folder:abc"));
}

#[test]
fn parse_chat_event_join_and_leave() {
    let chat_id = saved();
    assert_eq!(
        parse_chat_event(&json!({"chat_id": chat_id, "data": {"type": "join"}})),
        ChatEvent::Join {
            chat_id: chat_id.clone()
        }
    );
    assert_eq!(
        parse_chat_event(&json!({"chat_id": chat_id, "data": {"type": "leave"}})),
        ChatEvent::Leave { chat_id }
    );
}

#[test]
fn parse_chat_event_negatives() {
    let chat_id = saved();
    assert_eq!(
        parse_chat_event(&json!({"chat_id": "temporary:x", "data": {"type": "join"}})),
        ChatEvent::Invalid
    );
    assert_eq!(
        parse_chat_event(&json!({"chat_id": chat_id, "data": {"type": "typing"}})),
        ChatEvent::Unsupported
    );
    assert_eq!(parse_chat_event(&json!({})), ChatEvent::Unsupported);
    assert_eq!(
        parse_chat_event(&json!({"chat_id": 7, "data": {"type": "join"}})),
        ChatEvent::Invalid
    );
    assert_eq!(
        parse_chat_event(&json!({"data": {"type": "join"}})),
        ChatEvent::Invalid
    );
}

#[test]
fn room_names_match_vendor_convention() {
    assert_eq!(chat_room("abc"), "chat:abc");
    let user = Uuid::now_v7();
    assert_eq!(user_room(user), format!("user:{user}"));
}

#[tokio::test]
async fn chat_access_is_owner_only() {
    let rt = TestRealtime::new();
    let (owner, _, _) = rt.add_session("Owner").await;
    let (other, _, _) = rt.add_session("Other").await;
    let chat = rt.add_chat(owner).await;

    assert!(can_read_chat(&*rt.chats, owner, &chat.to_string()).await);
    assert!(!can_read_chat(&*rt.chats, other, &chat.to_string()).await);
    assert!(!can_read_chat(&*rt.chats, owner, &saved()).await);
    assert!(!can_read_chat(&*rt.chats, owner, "not-a-uuid").await);
}

#[tokio::test]
async fn decide_chat_event_happy_and_denied() {
    let rt = TestRealtime::new();
    let (owner, _, _) = rt.add_session("Owner").await;
    let (other, _, _) = rt.add_session("Other").await;
    let chat = rt.add_chat(owner).await;
    let chat_id = chat.to_string();

    let join = json!({"chat_id": chat_id, "data": {"type": "join"}});
    assert_eq!(
        decide_chat_event(&*rt.chats, owner, &join).await,
        ChatDecision::Join {
            chat_id: chat_id.clone()
        }
    );
    assert_eq!(
        decide_chat_event(&*rt.chats, other, &join).await,
        ChatDecision::Deny
    );
    let leave = json!({"chat_id": chat_id, "data": {"type": "leave"}});
    assert_eq!(
        decide_chat_event(&*rt.chats, other, &leave).await,
        ChatDecision::Leave {
            chat_id: chat_id.clone()
        }
    );
    let bad = json!({"chat_id": "temporary:x", "data": {"type": "join"}});
    assert_eq!(
        decide_chat_event(&*rt.chats, owner, &bad).await,
        ChatDecision::Deny
    );
    let typing = json!({"chat_id": chat_id, "data": {"type": "typing"}});
    assert_eq!(
        decide_chat_event(&*rt.chats, owner, &typing).await,
        ChatDecision::Ignore
    );
}

#[test]
fn message_envelope_direct_shape() {
    let data = event_data("status", json!({"description": "thinking"}));
    let envelope = message_envelope("chat-1", "msg-1", false, &data);
    assert_eq!(
        envelope,
        json!({
            "chat_id": "chat-1",
            "message_id": "msg-1",
            "data": {"type": "status", "data": {"description": "thinking"}},
        })
    );
    assert!(envelope.get("internal").is_none());
    assert!(envelope.get("shared").is_none());
    assert!(envelope.get("message_id").is_some());

    let internal = message_envelope("chat-1", "msg-1", true, &data);
    assert_eq!(internal["internal"], json!(true));
    assert_eq!(
        internal.as_object().unwrap().keys().count(),
        4,
        "internal envelope carries exactly 4 keys"
    );
}

#[test]
fn shared_message_envelope_shape() {
    let user = Uuid::now_v7();
    let data = event_data("response:completion", json!({"sequence": 1}));
    let envelope = shared_message_envelope("chat-1", "msg-1", user, &data);
    assert_eq!(
        envelope,
        json!({
            "chat_id": "chat-1",
            "message_id": "msg-1",
            "user_id": user.to_string(),
            "shared": true,
            "data": {"type": "response:completion", "data": {"sequence": 1}},
        })
    );
}

#[test]
fn typing_envelope_shape() {
    let user = PresenceUser::new(Uuid::now_v7(), "Ada");
    let envelope = typing_envelope("chat-1", &user, true);
    assert_eq!(
        envelope,
        json!({
            "chat_id": "chat-1",
            "user_id": user.id.to_string(),
            "user": {"id": user.id.to_string(), "name": "Ada"},
            "shared": true,
            "data": {"type": KIND_TYPING, "data": {"typing": true}},
        })
    );
    assert!(envelope.get("message_id").is_none());
    assert!(envelope.get("internal").is_none());
}

#[test]
fn chat_presence_envelope_sorts_and_dedupes_users() {
    let first = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
    let second = Uuid::parse_str("ffffffff-ffff-ffff-ffff-ffffffffffff").unwrap();
    let users = vec![
        PresenceUser::new(second, "Zed"),
        PresenceUser::new(first, "Ada"),
        PresenceUser::new(second, "Zed"),
    ];
    let envelope = chat_presence_envelope("chat-1", &users);
    assert_eq!(
        envelope,
        json!({
            "chat_id": "chat-1",
            "shared": true,
            "data": {
                "type": KIND_CHAT_PRESENCE,
                "data": {"users": [
                    {"id": first.to_string(), "name": "Ada"},
                    {"id": second.to_string(), "name": "Zed"},
                ]},
            },
        })
    );
    assert!(envelope.get("message_id").is_none());
}

#[test]
fn chat_access_and_children_envelopes() {
    assert_eq!(
        chat_access_envelope("chat-1"),
        json!({
            "chat_id": "chat-1",
            "shared": true,
            "data": {"type": KIND_CHAT_ACCESS, "data": {}},
        })
    );
    assert_eq!(
        chat_children_envelope("chat-1"),
        json!({
            "chat_id": "chat-1",
            "data": {"type": KIND_CHAT_CHILDREN},
        })
    );
}

#[test]
fn data_only_notice_envelopes() {
    assert_eq!(
        access_updated_envelope(),
        json!({"data": {"type": KIND_ACCESS_UPDATED}})
    );
    assert_eq!(
        notice_envelope(KIND_NOTIFICATIONS_CHANGED, None),
        json!({"data": {"type": KIND_NOTIFICATIONS_CHANGED}})
    );
    assert_eq!(
        notice_envelope(KIND_NOTE_UPDATED, Some(json!({"id": "n1"}))),
        json!({"data": {"type": KIND_NOTE_UPDATED, "data": {"id": "n1"}}})
    );
    assert_eq!(
        notice_envelope(KIND_CANVAS_ACCESS_UPDATED, Some(json!({"id": "c1"}))),
        json!({"data": {"type": KIND_CANVAS_ACCESS_UPDATED, "data": {"id": "c1"}}})
    );
    assert_eq!(
        notice_envelope(KIND_ARTIFACT_ACCESS_UPDATED, Some(json!({"id": "a1"}))),
        json!({"data": {"type": KIND_ARTIFACT_ACCESS_UPDATED, "data": {"id": "a1"}}})
    );
}

#[test]
fn shared_event_whitelist_and_completion_filter() {
    let status = event_data("status", json!({"description": "x"}));
    assert_eq!(shared_event(&status), Some(status.clone()));

    let delta = event_data(
        "response:completion",
        json!({"type": "response.output_text.delta", "delta": "hi", "sequence": 2}),
    );
    assert_eq!(shared_event(&delta), Some(delta.clone()));

    let filtered = shared_event(&event_data(
        "chat:completion",
        json!({
            "done": true,
            "output": [],
            "title": "New title",
            "usage": {"total_tokens": 5},
            "selected_model_id": "m1",
            "has_upcoming_reply": true,
            "sequence": 4,
        }),
    ))
    .unwrap();
    assert_eq!(
        filtered.data,
        json!({
            "done": true,
            "output": [],
            "usage": {"total_tokens": 5},
            "selected_model_id": "m1",
            "sequence": 4,
        })
    );

    assert_eq!(shared_event(&event_data("chat:title", json!("t"))), None);
    assert_eq!(shared_event(&event_data("chat:prompt", json!({}))), None);
}

#[test]
fn socket_sessions_registry_and_presence() {
    let sessions = SocketSessions::new();
    let a = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
    let b = Uuid::parse_str("ffffffff-ffff-ffff-ffff-ffffffffffff").unwrap();
    sessions.set(
        "sid-a1",
        SocketIdentity {
            user_id: a,
            name: "Ada".into(),
        },
    );
    sessions.set(
        "sid-a2",
        SocketIdentity {
            user_id: a,
            name: "Ada".into(),
        },
    );
    sessions.set(
        "sid-b",
        SocketIdentity {
            user_id: b,
            name: "Zed".into(),
        },
    );

    assert_eq!(sessions.get("sid-b").unwrap().name, "Zed");
    let presence =
        sessions.presence(["sid-b", "sid-a1", "sid-a2", "sid-unknown"].map(String::from));
    assert_eq!(
        presence,
        vec![PresenceUser::new(a, "Ada"), PresenceUser::new(b, "Zed"),]
    );
    assert!(sessions.remove("sid-a1").is_some());
    assert!(sessions.get("sid-a1").is_none());
    assert_eq!(
        sessions.presence(["sid-a1", "sid-a2"].map(String::from)),
        vec![PresenceUser::new(a, "Ada")]
    );
}
