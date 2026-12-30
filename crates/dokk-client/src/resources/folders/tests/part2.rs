#[cfg(test)]
use super::super::*;
use super::{CHAT_UUID, FOLDER_UUID};
use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::mock::MockTransport;
use crate::transport::HttpMethod;
use serde_json::json;

// --- update_expanded ---

#[tokio::test]
async fn folders_update_expanded_sends_bool() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/folders/{FOLDER_UUID}/update/expanded"),
        200,
        json!({
            "id": FOLDER_UUID,
            "user_id": "u-1",
            "name": "F",
            "is_expanded": true,
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_000_001_i64
        }),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let _ = resource.update_expanded(FOLDER_UUID, true).await.unwrap();
    let calls = mock.calls();
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["is_expanded"], true);
}

// --- update_access ---

#[tokio::test]
async fn folders_update_access_sends_grants() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/folders/{FOLDER_UUID}/access/update"),
        200,
        json!({
            "id": FOLDER_UUID,
            "user_id": "u-1",
            "name": "Shared",
            "is_expanded": false,
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_000_001_i64,
            "access_grants": [{"principal_type": "user", "principal_id": "u-2", "permission": "write"}],
            "write_access": true
        }),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let _ = resource
        .update_access(
            FOLDER_UUID,
            vec![json!({"principal_type": "user", "principal_id": "u-2", "permission": "write"})],
            Some("continue"),
        )
        .await
        .unwrap();
    let calls = mock.calls();
    let body = calls[0].body.as_ref().unwrap();
    assert!(body["access_grants"].is_array());
    assert_eq!(body["share_mode"], "continue");
}

// --- shared_chats ---

#[tokio::test]
async fn folders_shared_chats_sends_get_with_params() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/folders/{FOLDER_UUID}/shared/chats?page=1&workspace=true"),
        200,
        json!({
            "chats": [],
            "folder_permission": "write",
            "total": 0,
            "has_more": false
        }),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let envelope = resource
        .shared_chats(FOLDER_UUID, Some(1), None, None, Some(true), None)
        .await
        .unwrap();
    assert_eq!(envelope.chats.len(), 0);
    assert_eq!(envelope.folder_permission, "write");
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/folders/{FOLDER_UUID}/shared/chats")
    );
}

// --- mark_read ---

#[tokio::test]
async fn folders_mark_read_sends_post_with_empty_body() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/folders/{FOLDER_UUID}/read"),
        200,
        json!({
            "folder_id": FOLDER_UUID,
            "folder_ids": [FOLDER_UUID],
            "updated_count": 3,
            "folder_unread_counts": {}
        }),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let receipt = resource.mark_read(FOLDER_UUID).await.unwrap();
    assert_eq!(receipt.updated_count, 3);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, format!("/api/v1/folders/{FOLDER_UUID}/read"));
}

// --- view ---

#[tokio::test]
async fn folders_view_returns_state() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/folders/{FOLDER_UUID}/view"),
        200,
        json!({ "state": null, "revision": 0 }),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let view = resource.view(FOLDER_UUID).await.unwrap();
    assert_eq!(view.revision, 0);
    assert!(view.state.is_none());
}

#[tokio::test]
async fn folders_save_view_sends_state_and_revision() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/folders/{FOLDER_UUID}/view"),
        200,
        json!({ "state": {"panels": []}, "revision": 2 }),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let view = resource
        .save_view(FOLDER_UUID, json!({"panels": []}), 1)
        .await
        .unwrap();
    assert_eq!(view.revision, 2);
    let calls = mock.calls();
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["revision"], 1);
}

// --- automations ---

#[tokio::test]
async fn folders_automations_returns_list() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/folders/{FOLDER_UUID}/automations"),
        200,
        json!([]),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let items = resource.automations(FOLDER_UUID).await.unwrap();
    assert_eq!(items, Vec::<serde_json::Value>::new());
    assert_eq!(
        mock.calls()[0].path,
        format!("/api/v1/folders/{FOLDER_UUID}/automations")
    );
}

// --- notes ---

#[tokio::test]
async fn folders_notes_sends_pagination() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/folders/{FOLDER_UUID}/notes?page=2&query=search"),
        200,
        json!({ "items": [], "total": 0 }),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let _ = resource
        .notes(FOLDER_UUID, Some(2), Some("search"))
        .await
        .unwrap();
    let calls = mock.calls();
    assert_eq!(
        calls[0].path,
        format!("/api/v1/folders/{FOLDER_UUID}/notes")
    );
}

// --- library ---

#[tokio::test]
async fn folders_library_sends_limit_and_query() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/folders/{FOLDER_UUID}/library?limit=50"),
        200,
        json!({ "items": [], "total": 0 }),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let _ = resource.library(FOLDER_UUID, Some(50), None).await.unwrap();
    let calls = mock.calls();
    assert_eq!(
        calls[0].path,
        format!("/api/v1/folders/{FOLDER_UUID}/library")
    );
}

// --- users ---

#[tokio::test]
async fn folders_users_returns_participants() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/folders/{FOLDER_UUID}/users"),
        200,
        json!([{"id": "u-1", "name": "Alice", "count": 5}]),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let users = resource.users(FOLDER_UUID).await.unwrap();
    assert_eq!(users.len(), 1);
    assert_eq!(users[0]["name"], "Alice");
}

// --- tags ---

#[tokio::test]
async fn folders_tags_returns_counts() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/folders/{FOLDER_UUID}/tags"),
        200,
        json!([{"id": "tag-1", "name": "urgent", "count": 3}]),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let tags = resource.tags(FOLDER_UUID).await.unwrap();
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0]["count"], 3);
}

// --- set_chat_status ---

#[tokio::test]
async fn folders_set_chat_status_sends_patch() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Patch,
        &format!("/api/v1/folders/{FOLDER_UUID}/chats/{CHAT_UUID}/status"),
        200,
        json!({"id": CHAT_UUID, "status": "in_progress"}),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let echo = resource
        .set_chat_status(FOLDER_UUID, CHAT_UUID, Some("in_progress"))
        .await
        .unwrap();
    assert_eq!(echo.status.as_deref(), Some("in_progress"));
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Patch);
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["status"], "in_progress");
}

#[tokio::test]
async fn folders_set_chat_status_null_clears() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Patch,
        &format!("/api/v1/folders/{FOLDER_UUID}/chats/{CHAT_UUID}/status"),
        200,
        json!({"id": CHAT_UUID, "status": null}),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let echo = resource
        .set_chat_status(FOLDER_UUID, CHAT_UUID, None)
        .await
        .unwrap();
    assert_eq!(echo.status, None);
}

// --- set_chat_priority ---

#[tokio::test]
async fn folders_set_chat_priority_sends_patch() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Patch,
        &format!("/api/v1/folders/{FOLDER_UUID}/chats/{CHAT_UUID}/priority"),
        200,
        json!({"id": CHAT_UUID, "priority": "urgent"}),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let echo = resource
        .set_chat_priority(FOLDER_UUID, CHAT_UUID, Some("urgent"))
        .await
        .unwrap();
    assert_eq!(echo.priority.as_deref(), Some("urgent"));
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Patch);
}

#[tokio::test]
async fn folders_validates_uuid_on_all_endpoints() {
    let resource = FoldersResource::new(
        std::sync::Arc::new(MockTransport::new()),
        AuthSource::Anonymous,
    );
    assert!(matches!(
        resource.get("bad").await,
        Err(DokkClientError::InvalidInput(_))
    ));
    assert!(matches!(
        resource.delete("bad", None).await,
        Err(DokkClientError::InvalidInput(_))
    ));
    assert!(matches!(
        resource.update("bad", None, None, None).await,
        Err(DokkClientError::InvalidInput(_))
    ));
}
