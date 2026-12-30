//! Wire-shape tests for list, search, count, and upload operations.
use std::sync::Arc;

use serde_json::json;

use crate::auth::AuthSource;
use crate::mock::{BodyKind, MockTransport};
use crate::resources::files::core::FilesResource;
use crate::transport::HttpMethod;

const FILE_ID: &str = "aaaaaaaa-1111-4bbb-8ccc-dddddddddddd";
const USER_ID: &str = "eeeeeeee-2222-4fff-8aaa-bbbbbbbbbbbb";

fn file_json() -> serde_json::Value {
    json!({
        "id": FILE_ID,
        "user_id": USER_ID,
        "hash": "abc123",
        "filename": "test.md",
        "data": {"status": "completed", "content": "hello"},
        "meta": {"name": "test.md", "content_type": "text/markdown", "size": 5},
        "created_at": 1_700_000_000_i64,
        "updated_at": 1_700_000_001_i64
    })
}

// --- list ---

#[tokio::test]
async fn list_uses_trailing_slash_get() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/files/",
        200,
        json!({"items": [file_json()], "total": 1}),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let resp = res.list(None, None).await.unwrap();
    assert_eq!(resp.total, 1);
    assert_eq!(resp.items[0].filename, "test.md");

    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/files/");
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

#[tokio::test]
async fn list_encodes_page_and_content_params() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/files/?page=2&content=false",
        200,
        json!({"items": [], "total": 0}),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    res.list(Some(2), Some(false)).await.unwrap();

    let calls = mock.calls();
    assert_eq!(calls[0].path, "/api/v1/files/");
    let q = &calls[0].query;
    assert!(q.iter().any(|(k, v)| k == "page" && v == "2"));
    assert!(q.iter().any(|(k, v)| k == "content" && v == "false"));
}

// --- search ---

#[tokio::test]
async fn search_sends_required_filename_query() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/files/search?filename=*.md",
        200,
        json!([file_json()]),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let files = res.search("*.md", None, None, None).await.unwrap();
    assert_eq!(files.len(), 1);

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/files/search");
    assert!(calls[0]
        .query
        .iter()
        .any(|(k, v)| k == "filename" && v == "*.md"));
}

#[tokio::test]
async fn search_encodes_all_optional_params() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/files/search?filename=doc&content=true&skip=10&limit=50",
        200,
        json!([file_json()]),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    res.search("doc", Some(true), Some(10), Some(50))
        .await
        .unwrap();

    let q = &mock.calls()[0].query;
    assert!(q.iter().any(|(k, v)| k == "skip" && v == "10"));
    assert!(q.iter().any(|(k, v)| k == "limit" && v == "50"));
    assert!(q.iter().any(|(k, v)| k == "content" && v == "true"));
}

// --- search_user ---

#[tokio::test]
async fn search_user_path_no_required_params() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(HttpMethod::Get, "/api/v1/files/user/search", 200, json!([]));
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let files = res.search_user(None, None, None, None).await.unwrap();
    assert_eq!(files.len(), 0);

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/files/user/search");
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

#[tokio::test]
async fn search_user_encodes_filename_param() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/files/user/search?filename=report",
        200,
        json!([file_json()]),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    res.search_user(Some("report"), None, None, None)
        .await
        .unwrap();

    let q = &mock.calls()[0].query;
    assert!(q.iter().any(|(k, v)| k == "filename" && v == "report"));
}

// --- count / count_user ---

#[tokio::test]
async fn count_uses_get_method_and_exact_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned_raw(HttpMethod::Get, "/api/v1/files/count", 200, "42");
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let n = res.count().await.unwrap();
    assert_eq!(n, 42);

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/files/count");
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

#[tokio::test]
async fn count_user_uses_own_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned_raw(HttpMethod::Get, "/api/v1/files/user/count", 200, "7");
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let n = res.count_user().await.unwrap();
    assert_eq!(n, 7);

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/files/user/count");
}

// --- upload ---

#[tokio::test]
async fn upload_sends_multipart_post_to_trailing_slash() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/files/?process=true",
        200,
        json!({
            "id": FILE_ID, "user_id": USER_ID, "filename": "note.txt",
            "created_at": 1_700_000_000_i64,
            "status": true
        }),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let resp = res
        .upload(
            "note.txt",
            "text/plain",
            b"hello".to_vec(),
            None,
            Some(true),
        )
        .await
        .unwrap();
    assert_eq!(resp.file.filename, "note.txt");
    assert_eq!(resp.status, Some(true));

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, "/api/v1/files/");
    assert_eq!(calls[0].body_kind, BodyKind::Multipart);
    assert!(calls[0]
        .query
        .iter()
        .any(|(k, v)| k == "process" && v == "true"));
}

#[tokio::test]
async fn upload_timestamps_are_seconds() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/files/",
        200,
        json!({
            "id": FILE_ID, "user_id": USER_ID, "filename": "x.md",
            "created_at": 1_700_000_000_i64,
            "updated_at": 1_700_000_005_i64
        }),
    );
    let res = FilesResource::new(mock.clone(), AuthSource::Anonymous);
    let resp = res
        .upload("x.md", "text/markdown", vec![42u8], None, None)
        .await
        .unwrap();
    // timestamps are Unix seconds, not milliseconds or nanoseconds
    assert_eq!(resp.file.created_at, 1_700_000_000);
    assert_eq!(resp.file.updated_at, Some(1_700_000_005));
}
