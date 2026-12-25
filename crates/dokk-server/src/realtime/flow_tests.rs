//! Flow tests against the `RealtimeHandle` broadcast port (`MockRealtimeHandle`).

use serde_json::json;
use uuid::Uuid;

use super::emit::{
    completion_done_event, completion_snapshot_event, emit_chat_children, emit_message_event,
    emit_user_notice, response_completion_event, MessageEventTarget,
};
use super::envelope::{
    event_data, KIND_CHAT_COMPLETION, KIND_NOTIFICATIONS_CHANGED, KIND_RESPONSE_COMPLETION,
};
use crate::infra::realtime_mocks::{MockRealtimeHandle, SendTarget};
use crate::store::realtime::RealtimeHandle;

fn ids() -> (Uuid, String, String) {
    (
        Uuid::now_v7(),
        Uuid::now_v7().to_string(),
        Uuid::now_v7().to_string(),
    )
}

fn delta(text: &str) -> serde_json::Value {
    json!({
        "type": "response.output_text.delta",
        "item_id": "item-1",
        "output_index": 0,
        "content_index": 0,
        "delta": text,
    })
}

#[tokio::test]
async fn flow_delta_stream_direct_and_shared_with_sequence() {
    let handle = MockRealtimeHandle::default();
    let (user, chat_id, message_id) = ids();
    let target = MessageEventTarget::new(user, &chat_id, &message_id);

    let first = response_completion_event(&handle, &chat_id, &message_id, delta("Hel"));
    assert_eq!(first.kind, KIND_RESPONSE_COMPLETION);
    emit_message_event(&handle, &target, first, Some("sid-requester"))
        .await
        .unwrap();
    let second = response_completion_event(&handle, &chat_id, &message_id, delta("lo"));
    emit_message_event(&handle, &target, second, Some("sid-requester"))
        .await
        .unwrap();

    let sends = handle.sends();
    assert_eq!(sends.len(), 4);

    assert_eq!(sends[0].target, SendTarget::User(user));
    assert_eq!(sends[0].event, "events");
    assert_eq!(sends[0].payload["chat_id"], chat_id);
    assert_eq!(sends[0].payload["message_id"], message_id);
    assert_eq!(sends[0].payload["data"]["type"], KIND_RESPONSE_COMPLETION);
    assert_eq!(sends[0].payload["data"]["data"]["delta"], "Hel");
    assert_eq!(sends[0].payload["data"]["data"]["sequence"], 1);
    assert!(sends[0].payload.get("shared").is_none());
    assert!(sends[0].payload.get("internal").is_none());

    assert_eq!(
        sends[1].target,
        SendTarget::Chat {
            chat_id: chat_id.clone(),
            skip_sid: Some("sid-requester".into()),
        }
    );
    assert_eq!(sends[1].payload["user_id"], user.to_string());
    assert_eq!(sends[1].payload["shared"], true);
    assert_eq!(sends[1].payload["data"]["data"]["delta"], "Hel");
    assert_eq!(sends[1].payload["data"]["data"]["sequence"], 1);
    assert!(sends[1].payload.get("internal").is_none());

    assert_eq!(sends[2].payload["data"]["data"]["delta"], "lo");
    assert_eq!(sends[3].payload["data"]["data"]["sequence"], 2);
}

#[tokio::test]
async fn flow_internal_events_only_reach_user_room() {
    let handle = MockRealtimeHandle::default();
    let (user, chat_id, message_id) = ids();
    let target = MessageEventTarget::new(user, &chat_id, &message_id).internal(true);

    emit_message_event(
        &handle,
        &target,
        event_data("status", json!({"description": "tool running"})),
        Some("sid-1"),
    )
    .await
    .unwrap();

    let sends = handle.sends();
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].target, SendTarget::User(user));
    assert_eq!(sends[0].payload["internal"], true);
    assert_eq!(sends[0].payload["data"]["type"], "status");
    assert!(sends[0].payload.get("shared").is_none());
}

#[tokio::test]
async fn flow_snapshot_and_done_sequence_lifecycle() {
    let handle = MockRealtimeHandle::default();
    let (user, chat_id, message_id) = ids();
    let target = MessageEventTarget::new(user, &chat_id, &message_id);
    let output = json!([{"type": "message", "content": []}]);

    let snapshot = completion_snapshot_event(&handle, &chat_id, &message_id, &output);
    assert_eq!(snapshot.kind, KIND_CHAT_COMPLETION);
    assert_eq!(snapshot.data["sequence"], 1);
    assert_eq!(snapshot.data["output"], output);
    emit_message_event(&handle, &target, snapshot, None)
        .await
        .unwrap();

    let next = response_completion_event(&handle, &chat_id, &message_id, delta("x"));
    assert_eq!(next.data["sequence"], 2);

    let done = completion_done_event(
        &handle,
        &chat_id,
        &message_id,
        &output,
        "Final title",
        Some(json!({"total_tokens": 7})),
    );
    assert_eq!(done.kind, KIND_CHAT_COMPLETION);
    assert_eq!(done.data["done"], true);
    assert_eq!(done.data["output"], output);
    assert_eq!(done.data["title"], "Final title");
    assert_eq!(done.data["usage"], json!({"total_tokens": 7}));
    assert!(done.data.get("sequence").is_none());
    emit_message_event(&handle, &target, done, None)
        .await
        .unwrap();

    // `done:true` cleared the baseline: the next stream starts at 1 again.
    let restarted = response_completion_event(&handle, &chat_id, &message_id, delta("y"));
    assert_eq!(restarted.data["sequence"], 1);
}

#[tokio::test]
async fn flow_done_without_usage_omits_usage() {
    let handle = MockRealtimeHandle::default();
    let done = completion_done_event(&handle, "chat", "msg", &json!([]), "", None);
    assert_eq!(done.data, json!({"done": true, "output": [], "title": ""}));
}

#[tokio::test]
async fn flow_chat_completion_shared_copy_is_key_filtered() {
    let handle = MockRealtimeHandle::default();
    let (user, chat_id, message_id) = ids();
    let target = MessageEventTarget::new(user, &chat_id, &message_id);
    let done = completion_done_event(
        &handle,
        &chat_id,
        &message_id,
        &json!([]),
        "Final title",
        Some(json!({"total_tokens": 3})),
    );
    emit_message_event(&handle, &target, done, None)
        .await
        .unwrap();

    let sends = handle.sends();
    assert_eq!(sends.len(), 2);
    assert_eq!(sends[0].payload["data"]["data"]["title"], "Final title");
    assert_eq!(
        sends[1].payload["data"]["data"],
        json!({
            "done": true,
            "output": [],
            "usage": {"total_tokens": 3},
        }),
        "shared chat:completion copy keeps only contract whitelist keys"
    );
    assert_eq!(
        sends[1].target,
        SendTarget::Chat {
            chat_id,
            skip_sid: None
        }
    );
}

#[tokio::test]
async fn flow_shared_kind_whitelist_selects_targets() {
    let handle = MockRealtimeHandle::default();
    let (user, chat_id, message_id) = ids();
    let target = MessageEventTarget::new(user, &chat_id, &message_id);

    emit_message_event(
        &handle,
        &target,
        event_data("chat:title", json!("Renamed")),
        None,
    )
    .await
    .unwrap();
    assert_eq!(handle.sends().len(), 1);
    assert_eq!(handle.sends()[0].target, SendTarget::User(user));

    handle.clear();
    emit_message_event(
        &handle,
        &target,
        event_data("status", json!({"description": "working"})),
        None,
    )
    .await
    .unwrap();
    assert_eq!(handle.sends().len(), 2);

    handle.clear();
    emit_message_event(
        &handle,
        &target,
        event_data("chat:messages", json!({"messages": []})),
        None,
    )
    .await
    .unwrap();
    let sends = handle.sends();
    assert_eq!(sends.len(), 1, "chat:messages skips the direct user copy");
    assert!(matches!(sends[0].target, SendTarget::Chat { .. }));
}

#[tokio::test]
async fn flow_temporary_chat_skips_shared_copy() {
    let handle = MockRealtimeHandle::default();
    let (user, _, message_id) = ids();
    let target = MessageEventTarget::new(user, "temporary:abc123", &message_id);
    let event = response_completion_event(&handle, "temporary:abc123", &message_id, delta("hi"));
    emit_message_event(&handle, &target, event, Some("sid-1"))
        .await
        .unwrap();

    let sends = handle.sends();
    assert_eq!(sends.len(), 1);
    assert_eq!(sends[0].target, SendTarget::User(user));
}

#[tokio::test]
async fn flow_chat_children_and_user_notices() {
    let handle = MockRealtimeHandle::default();
    let (user, chat_id, _) = ids();

    emit_chat_children(&handle, user, &chat_id).await.unwrap();
    emit_user_notice(&handle, user, KIND_NOTIFICATIONS_CHANGED, None)
        .await
        .unwrap();

    let sends = handle.sends();
    assert_eq!(sends.len(), 2);
    assert_eq!(sends[0].target, SendTarget::User(user));
    assert_eq!(sends[0].event, "events");
    assert_eq!(
        sends[0].payload,
        json!({"chat_id": chat_id, "data": {"type": "chat:children"}})
    );
    assert_eq!(
        sends[1].payload,
        json!({"data": {"type": KIND_NOTIFICATIONS_CHANGED}})
    );
}

#[tokio::test]
async fn flow_sid_target_and_raw_trait_methods_record() {
    let handle = MockRealtimeHandle::default();
    handle
        .send_to_sid(
            "sid-9",
            "events",
            json!({"data": {"type": "access:updated"}}),
        )
        .await
        .unwrap();
    handle
        .send_to_chat("chat-1", "events", json!({"x": 1}), Some("sid-9"))
        .await
        .unwrap();
    let sends = handle.sends();
    assert_eq!(sends[0].target, SendTarget::Sid("sid-9".into()));
    assert_eq!(
        sends[1].target,
        SendTarget::Chat {
            chat_id: "chat-1".into(),
            skip_sid: Some("sid-9".into()),
        }
    );
}

#[tokio::test]
async fn flow_sequences_are_isolated_per_chat_and_message() {
    let handle = MockRealtimeHandle::default();
    assert_eq!(handle.next_sequence("chat-a", "msg-1"), 1);
    assert_eq!(handle.next_sequence("chat-a", "msg-2"), 1);
    assert_eq!(handle.next_sequence("chat-b", "msg-1"), 1);
    assert_eq!(handle.next_sequence("chat-a", "msg-1"), 2);
    handle.clear_sequence("chat-a", "msg-1");
    assert_eq!(handle.next_sequence("chat-a", "msg-1"), 1);
    assert_eq!(handle.next_sequence("chat-a", "msg-2"), 2);
}
