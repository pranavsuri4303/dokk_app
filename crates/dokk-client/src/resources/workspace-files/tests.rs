//! Wire-shape tests for the read-only `workspace-files` browser (R4).
use std::sync::Arc;

use serde_json::json;

use crate::auth::AuthSource;
use crate::mock::MockTransport;
use crate::resources::workspace_files::WorkspaceFilesResource;
use crate::transport::HttpMethod;

const WS_UUID: &str = "aaaaaaaa-1111-4bbb-8ccc-dddddddddddd";

fn listing_json() -> serde_json::Value {
    json!({
        "path": "src",
        "entries": [
            { "name": "lib.rs", "path": "src/lib.rs", "kind": "file", "hidden": false, "size": 42 },
            { "name": "bin", "path": "src/bin", "kind": "directory", "hidden": false }
        ],
        "truncated": false,
        "incomplete": false
    })
}

// --- list ---

#[tokio::test]
async fn list_sends_optional_query_params() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/workspaces/{WS_UUID}/files?path=src&hidden=true&respectIgnore=true"),
        200,
        listing_json(),
    );
    let res = WorkspaceFilesResource::new(mock.clone(), AuthSource::Anonymous);
    let listing = res
        .list(WS_UUID, Some("src"), Some(true), Some(true))
        .await
        .unwrap();
    assert_eq!(listing.path, "src");
    assert_eq!(listing.entries.len(), 2);
    assert_eq!(listing.entries[0].size, Some(42));

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, format!("/api/v1/workspaces/{WS_UUID}/files"));
    let q = &calls[0].query;
    assert!(q.iter().any(|(k, v)| k == "path" && v == "src"));
    assert!(q.iter().any(|(k, v)| k == "hidden" && v == "true"));
    assert!(q.iter().any(|(k, v)| k == "respectIgnore" && v == "true"));
}

#[tokio::test]
async fn list_omits_unset_params() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/workspaces/{WS_UUID}/files"),
        200,
        listing_json(),
    );
    let res = WorkspaceFilesResource::new(mock.clone(), AuthSource::Anonymous);
    res.list(WS_UUID, None, None, None).await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].path, format!("/api/v1/workspaces/{WS_UUID}/files"));
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

// --- stat ---

#[tokio::test]
async fn stat_sends_path_query_and_maps_absolute_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/workspaces/{WS_UUID}/file/stat?path=README.md"),
        200,
        json!({
            "path": "README.md",
            "absolutePath": "/ws/main/README.md",
            "kind": "file",
            "bytes": 12,
            "version": "1700000000000-12"
        }),
    );
    let res = WorkspaceFilesResource::new(mock.clone(), AuthSource::Anonymous);
    let stat = res.stat(WS_UUID, "README.md").await.unwrap();
    assert_eq!(stat.absolute_path, "/ws/main/README.md");
    assert_eq!(stat.bytes, Some(12));

    let calls = mock.calls();
    assert_eq!(
        calls[0].path,
        format!("/api/v1/workspaces/{WS_UUID}/file/stat")
    );
    assert!(calls[0]
        .query
        .iter()
        .any(|(k, v)| k == "path" && v == "README.md"));
}

// --- text ---

#[tokio::test]
async fn read_text_sends_offset_and_limit() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/workspaces/{WS_UUID}/file/text?path=a.rs&offset=2&limit=50"),
        200,
        json!({
            "path": "a.rs", "absolutePath": "/ws/main/a.rs", "kind": "file",
            "bytes": 100, "version": "v", "offset": 2, "lines": 2,
            "text": "line2\nline3", "eof": false
        }),
    );
    let res = WorkspaceFilesResource::new(mock.clone(), AuthSource::Anonymous);
    let text = res
        .read_text(WS_UUID, "a.rs", Some(2), Some(50))
        .await
        .unwrap();
    assert_eq!(text.text, "line2\nline3");
    assert!(!text.eof);

    let q = &mock.calls()[0].query;
    assert!(q.iter().any(|(k, v)| k == "offset" && v == "2"));
    assert!(q.iter().any(|(k, v)| k == "limit" && v == "50"));
}

// --- raw ---

#[tokio::test]
async fn read_raw_returns_unparsed_body_bytes() {
    let mock = Arc::new(MockTransport::new());
    mock.canned_raw(
        HttpMethod::Get,
        &format!("/api/v1/workspaces/{WS_UUID}/file/raw?path=logo.png&offset=0&length=4"),
        200,
        "PNG!",
    );
    let res = WorkspaceFilesResource::new(mock.clone(), AuthSource::Anonymous);
    let bytes = res
        .read_raw(WS_UUID, "logo.png", Some(0), Some(4))
        .await
        .unwrap();
    assert_eq!(bytes, b"PNG!".to_vec());

    let calls = mock.calls();
    assert_eq!(
        calls[0].path,
        format!("/api/v1/workspaces/{WS_UUID}/file/raw")
    );
    assert!(calls[0]
        .query
        .iter()
        .any(|(k, v)| k == "length" && v == "4"));
}

// --- search ---

#[tokio::test]
async fn search_posts_request_body() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/workspaces/{WS_UUID}/files/search"),
        200,
        json!({
            "matches": [
                { "path": "src/lib.rs", "name": "lib.rs", "kind": "file" }
            ],
            "truncated": false,
            "incomplete": true
        }),
    );
    let res = WorkspaceFilesResource::new(mock.clone(), AuthSource::Anonymous);
    let result = res
        .search(
            WS_UUID,
            "lib",
            &["target".to_string()],
            Some(true),
            Some(true),
        )
        .await
        .unwrap();
    assert_eq!(result.matches.len(), 1);
    assert!(result.incomplete);

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["query"], "lib");
    assert_eq!(body["excludedPaths"][0], "target");
    assert_eq!(body["includeHidden"], true);
    assert_eq!(body["respectGitignore"], true);
}

#[tokio::test]
async fn search_omits_optional_body_fields() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/workspaces/{WS_UUID}/files/search"),
        200,
        json!({ "matches": [], "truncated": false, "incomplete": false }),
    );
    let res = WorkspaceFilesResource::new(mock.clone(), AuthSource::Anonymous);
    res.search(WS_UUID, "x", &[], None, None).await.unwrap();

    let calls = mock.calls();
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["query"], "x");
    assert!(body.get("excludedPaths").is_none());
    assert!(body.get("includeHidden").is_none());
    assert!(body.get("respectGitignore").is_none());
}
