#[cfg(test)]
use super::super::*;
use super::{CHAT_UUID, FOLDER_UUID};
use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::mock::MockTransport;
use crate::transport::HttpMethod;
use serde_json::json;

// --- Delete ---

#[tokio::test]
async fn delete_sends_delete_and_returns_bool() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned_raw(
        HttpMethod::Delete,
        &format!("/api/v1/chats/{CHAT_UUID}"),
        200,
        "true",
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let result = resource.delete(CHAT_UUID).await.unwrap();
    assert!(result);
    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Delete);
    assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}"));
    assert_eq!(calls[0].body_kind, crate::mock::BodyKind::Empty);
}

#[tokio::test]
async fn delete_returns_false_from_server() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned_raw(
        HttpMethod::Delete,
        &format!("/api/v1/chats/{CHAT_UUID}"),
        200,
        "false",
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let result = resource.delete(CHAT_UUID).await.unwrap();
    assert!(!result);
}

#[tokio::test]
async fn delete_rejects_non_uuid() {
    let mock = std::sync::Arc::new(MockTransport::new());
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let err = resource.delete("bad").await.unwrap_err();
    assert!(matches!(err, DokkClientError::InvalidInput(_)));
    assert_eq!(mock.call_count(), 0);
}

// --- Pin status ---

#[tokio::test]
async fn pinned_status_sends_get_and_returns_bool() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned_raw(
        HttpMethod::Get,
        &format!("/api/v1/chats/{CHAT_UUID}/pinned"),
        200,
        "true",
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let pinned = resource.pinned_status(CHAT_UUID).await.unwrap();
    assert_eq!(pinned, Some(true));
    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}/pinned"));
}

#[tokio::test]
async fn pinned_status_null_when_chat_not_visible() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned_raw(
        HttpMethod::Get,
        &format!("/api/v1/chats/{CHAT_UUID}/pinned"),
        200,
        "null",
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let pinned = resource.pinned_status(CHAT_UUID).await.unwrap();
    assert_eq!(pinned, None);
}

// --- Toggle pin ---

#[tokio::test]
async fn toggle_pin_sends_empty_body_post() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/chats/{CHAT_UUID}/pin"),
        200,
        json!({
            "id": CHAT_UUID,
            "title": "Pinned Chat",
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_000_001_i64,
            "pinned": true,
            "archived": false
        }),
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let doc = resource.toggle_pin(CHAT_UUID).await.unwrap();
    assert_eq!(doc.id, CHAT_UUID);
    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}/pin"));
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(*body, json!({}));
}

// --- Children ---

#[tokio::test]
async fn children_lists_subagents_and_timers() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/chats/{CHAT_UUID}/children"),
        200,
        json!([
            {
                "id": "child-1",
                "title": "Subagent A",
                "type": "subagent",
                "status": "running",
                "created_at": 1_717_000_100_i64,
                "due_at": null
            },
            {
                "id": "child-2",
                "title": "Timer B",
                "type": "timer",
                "status": "scheduled",
                "created_at": 1_717_000_050_i64,
                "due_at": 1_718_000_000_i64
            }
        ]),
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let children = resource.children(CHAT_UUID).await.unwrap();
    assert_eq!(children.len(), 2);
    assert_eq!(children[0].r#type, "subagent");
    assert_eq!(children[0].status, "running");
    assert_eq!(children[0].due_at, None);
    assert_eq!(children[1].r#type, "timer");
    assert_eq!(children[1].due_at, Some(1_718_000_000));
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}/children"));
}

// --- Folder move ---

#[tokio::test]
async fn move_to_folder_sends_folder_id() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/chats/{CHAT_UUID}/folder"),
        200,
        json!({
            "id": CHAT_UUID,
            "title": "Moved",
            "folder_id": FOLDER_UUID,
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_000_001_i64,
            "archived": false
        }),
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let doc = resource
        .move_to_folder(CHAT_UUID, Some(FOLDER_UUID))
        .await
        .unwrap();
    assert_eq!(doc.id, CHAT_UUID);
    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}/folder"));
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["folder_id"], FOLDER_UUID);
}

#[tokio::test]
async fn move_to_folder_null_moves_out_of_folder() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/chats/{CHAT_UUID}/folder"),
        200,
        json!({
            "id": CHAT_UUID,
            "title": "Unfoldered",
            "folder_id": null,
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_000_001_i64,
            "archived": false
        }),
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let _ = resource.move_to_folder(CHAT_UUID, None).await.unwrap();
    let calls = mock.calls();
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["folder_id"], serde_json::Value::Null);
}

// --- Params ---

#[tokio::test]
async fn update_params_sends_patch_with_body() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Patch,
        &format!("/api/v1/chats/{CHAT_UUID}/params"),
        200,
        json!({"temperature": 0.7, "max_tokens": 4096}),
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let new_params = resource
        .update_params(CHAT_UUID, json!({"temperature": 0.7, "max_tokens": 4096}))
        .await
        .unwrap();
    assert_eq!(new_params["temperature"], 0.7);
    assert_eq!(new_params["max_tokens"], 4096);
    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Patch);
    assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}/params"));
    assert_eq!(calls[0].body_kind, crate::mock::BodyKind::Json);
}

// --- Tags ---

#[tokio::test]
async fn update_tags_sends_patch_with_name_and_color() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Patch,
        &format!("/api/v1/chats/{CHAT_UUID}/tags"),
        200,
        json!([
            {"id": "tag-1", "name": "urgent", "color": "#ff0000"}
        ]),
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let tags = resource
        .update_tags(CHAT_UUID, "urgent", "#ff0000")
        .await
        .unwrap();
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0]["name"], "urgent");
    assert_eq!(tags[0]["color"], "#ff0000");
    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Patch);
    assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}/tags"));
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["name"], "urgent");
    assert_eq!(body["color"], "#ff0000");
}
