#[cfg(test)]
use super::*;
use crate::auth::AuthSource;
use crate::mock::MockTransport;
use crate::transport::HttpMethod;
use serde_json::json;

const FOLDER_UUID: &str = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
const CHAT_UUID: &str = "11111111-2222-4333-8444-555555555555";

// --- list ---

#[tokio::test]
async fn folders_list_sends_get_no_params() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/folders/",
        200,
        json!([
            {
                "id": FOLDER_UUID,
                "user_id": "u-1",
                "name": "My Folder",
                "parent_id": null,
                "meta": {"icon": "📁"},
                "machine_id": null,
                "directory": null,
                "is_expanded": false,
                "unread_count": 0,
                "owner_name": null,
                "write_access": true,
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_001_i64
            }
        ]),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let folders = resource.list().await.unwrap();
    assert_eq!(folders.len(), 1);
    assert_eq!(folders[0].name, "My Folder");
    assert_eq!(folders[0].created_at, 1_717_000_000);
    assert_eq!(folders[0].updated_at, 1_717_000_001);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/folders/");
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

// --- active ---

#[tokio::test]
async fn folders_active_sends_get_no_params() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/folders/active",
        200,
        json!([
            {
                "id": FOLDER_UUID,
                "name": "Active Folder",
                "machine_id": null,
                "directory": null,
                "waiting": false,
                "running": true,
                "terminals": 0,
                "ports": [],
                "tabs": ["Chat 1"],
                "updated_at": 1_717_000_001_i64
            }
        ]),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let active = resource.active().await.unwrap();
    assert_eq!(active.len(), 1);
    assert!(active[0].running);
    assert_eq!(active[0].updated_at, 1_717_000_001);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/folders/active");
}

// --- create ---

#[tokio::test]
async fn folders_create_sends_post_with_body() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/folders/",
        200,
        json!({
            "id": FOLDER_UUID,
            "user_id": "u-1",
            "name": "New Folder",
            "parent_id": null,
            "is_expanded": false,
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_000_001_i64
        }),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let folder = resource
        .create("New Folder", None, None, None)
        .await
        .unwrap();
    assert_eq!(folder.name, "New Folder");
    assert_eq!(folder.created_at, 1_717_000_000);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, "/api/v1/folders/");
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["name"], "New Folder");
}

#[tokio::test]
async fn folders_create_with_parent_sends_parent_id() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/folders/",
        200,
        json!({
            "id": FOLDER_UUID,
            "user_id": "u-1",
            "name": "Child",
            "parent_id": "parent-uuid",
            "is_expanded": false,
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_000_001_i64
        }),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let _ = resource
        .create("Child", None, None, Some("parent-uuid"))
        .await
        .unwrap();
    let calls = mock.calls();
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["parent_id"], "parent-uuid");
}

// --- get ---

#[tokio::test]
async fn folders_get_returns_full_folder_response() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/folders/{FOLDER_UUID}"),
        200,
        json!({
            "id": FOLDER_UUID,
            "user_id": "u-1",
            "name": "My Folder",
            "parent_id": null,
            "is_expanded": false,
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_000_001_i64,
            "access_grants": [],
            "write_access": true
        }),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let resp = resource.get(FOLDER_UUID).await.unwrap();
    assert_eq!(resp.folder.name, "My Folder");
    assert!(resp.write_access);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, format!("/api/v1/folders/{FOLDER_UUID}"));
}

// --- delete ---

#[tokio::test]
async fn folders_delete_sends_delete_with_query() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned_raw(
        HttpMethod::Delete,
        &format!("/api/v1/folders/{FOLDER_UUID}?delete_contents=false"),
        200,
        "true",
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let result = resource.delete(FOLDER_UUID, Some(false)).await.unwrap();
    assert!(result);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Delete);
    assert_eq!(calls[0].path, format!("/api/v1/folders/{FOLDER_UUID}"));
}

#[tokio::test]
async fn folders_delete_defaults_contents_true_no_query() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned_raw(
        HttpMethod::Delete,
        &format!("/api/v1/folders/{FOLDER_UUID}"),
        200,
        "true",
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let _ = resource.delete(FOLDER_UUID, None).await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

// --- update ---

#[tokio::test]
async fn folders_update_sends_post_with_body() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/folders/{FOLDER_UUID}/update"),
        200,
        json!({
            "id": FOLDER_UUID,
            "user_id": "u-1",
            "name": "Renamed",
            "parent_id": null,
            "is_expanded": false,
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_000_100_i64
        }),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let folder = resource
        .update(FOLDER_UUID, Some("Renamed"), None, None)
        .await
        .unwrap();
    assert_eq!(folder.name, "Renamed");
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/folders/{FOLDER_UUID}/update")
    );
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["name"], "Renamed");
    assert!(body.get("data").is_none());
}

// --- update_parent ---

#[tokio::test]
async fn folders_update_parent_sends_post() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/folders/{FOLDER_UUID}/update/parent"),
        200,
        json!({
            "id": FOLDER_UUID,
            "user_id": "u-1",
            "name": "Child",
            "parent_id": "new-parent",
            "is_expanded": false,
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_000_001_i64
        }),
    );
    let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
    let _ = resource
        .update_parent(FOLDER_UUID, Some("new-parent"))
        .await
        .unwrap();
    let calls = mock.calls();
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["parent_id"], "new-parent");
}

#[cfg(test)]
mod misc;
