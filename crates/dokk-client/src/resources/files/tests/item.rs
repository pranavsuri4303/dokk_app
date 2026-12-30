//! Wire-shape tests for single-file operations: `get`, `delete`, `delete_all`,
//! `process_status`, `data_content`, `update_data_content`, `rename`.
use std::sync::Arc;

use serde_json::json;

use crate::auth::AuthSource;
use crate::mock::MockTransport;
use crate::resources::files::core::FilesResource;
use crate::transport::HttpMethod;

const FILE_ID: &str = "aaaaaaaa-1111-4bbb-8ccc-dddddddddddd";
const USER_ID: &str = "eeeeeeee-2222-4fff-8aaa-bbbbbbbbbbbb";

fn file_json() -> serde_json::Value {
    json!({
        "id": FILE_ID,
        "user_id": USER_ID,
        "filename": "doc.md",
        "data": {"status": "completed", "content": "# Hello"},
        "created_at": 1_700_000_000_i64,
        "updated_at": 1_700_000_001_i64,
        "full_text": true
    })
}

// --- get ---

#[tokio::test]
async fn get_uses_uuid_path_param() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/files/{FILE_ID}"),
        200,
        file_json(),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let detail = res.get(FILE_ID).await.unwrap();
    assert_eq!(detail.file.filename, "doc.md");
    assert!(detail.full_text);

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, format!("/api/v1/files/{FILE_ID}"));
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

#[tokio::test]
async fn get_rejects_non_uuid_id() {
    let res = FilesResource::new(Arc::new(MockTransport::new()), AuthSource::Anonymous);
    let err = res.get("not-a-uuid").await.unwrap_err();
    assert!(
        matches!(err, crate::error::DokkClientError::InvalidInput(_)),
        "expected InvalidInput, got {err:?}"
    );
}

// --- delete ---

#[tokio::test]
async fn delete_sends_delete_verb_to_id_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Delete,
        &format!("/api/v1/files/{FILE_ID}"),
        200,
        json!({"message": "File deleted successfully"}),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let msg = res.delete(FILE_ID).await.unwrap();
    assert_eq!(msg.message, "File deleted successfully");

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Delete);
    assert_eq!(calls[0].path, format!("/api/v1/files/{FILE_ID}"));
}

// --- delete_all ---

#[tokio::test]
async fn delete_all_sends_delete_to_all_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Delete,
        "/api/v1/files/all",
        200,
        json!({"message": "All files deleted successfully"}),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let msg = res.delete_all().await.unwrap();
    assert_eq!(msg.message, "All files deleted successfully");

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Delete);
    assert_eq!(calls[0].path, "/api/v1/files/all");
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

// --- process_status ---

#[tokio::test]
async fn process_status_uses_get_and_exact_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/files/{FILE_ID}/process/status"),
        200,
        json!({"status": "completed", "error": null}),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let status = res.process_status(FILE_ID).await.unwrap();
    assert_eq!(status.status, "completed");
    assert!(status.error.is_none());

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/files/{FILE_ID}/process/status")
    );
    // JSON poll — no stream param sent
    assert!(!calls[0].query.iter().any(|(k, _)| k == "stream"));
}

#[tokio::test]
async fn process_status_captures_error_field() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/files/{FILE_ID}/process/status"),
        200,
        json!({"status": "failed", "error": "unsupported format"}),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let status = res.process_status(FILE_ID).await.unwrap();
    assert_eq!(status.status, "failed");
    assert_eq!(status.error.as_deref(), Some("unsupported format"));
}

// --- data_content ---

#[tokio::test]
async fn data_content_uses_get_and_exact_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/files/{FILE_ID}/data/content"),
        200,
        json!({"content": "# Hello world"}),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let resp = res.data_content(FILE_ID).await.unwrap();
    assert_eq!(resp.content, "# Hello world");

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/files/{FILE_ID}/data/content")
    );
}

// --- update_data_content ---

#[tokio::test]
async fn update_data_content_posts_content_field() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/files/{FILE_ID}/data/content/update"),
        200,
        json!({"content": "new text"}),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let resp = res.update_data_content(FILE_ID, "new text").await.unwrap();
    assert_eq!(resp.content, "new text");

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/files/{FILE_ID}/data/content/update")
    );
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["content"], "new text");
}

// --- rename ---

#[tokio::test]
async fn rename_posts_filename_field() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/files/{FILE_ID}/rename"),
        200,
        json!({
            "id": FILE_ID, "user_id": USER_ID, "filename": "renamed.md",
            "created_at": 1_700_000_000_i64, "updated_at": 1_700_000_010_i64
        }),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let file = res.rename(FILE_ID, "renamed.md").await.unwrap();
    assert_eq!(file.filename, "renamed.md");

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, format!("/api/v1/files/{FILE_ID}/rename"));
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["filename"], "renamed.md");
}

#[tokio::test]
async fn rename_timestamps_are_unix_seconds() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/files/{FILE_ID}/rename"),
        200,
        json!({
            "id": FILE_ID, "user_id": USER_ID, "filename": "new.md",
            "created_at": 1_700_000_000_i64, "updated_at": 1_700_001_000_i64
        }),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let file = res.rename(FILE_ID, "new.md").await.unwrap();
    // timestamps must be epoch seconds, not milliseconds
    assert_eq!(file.created_at, 1_700_000_000);
    assert_eq!(file.updated_at, Some(1_700_001_000));
}
