//! Workspace-files HTTP wire tests (auth harness; mock stores + real temp dirs).
#![allow(missing_docs, clippy::assert_is_empty, clippy::too_many_lines)]

use axum::body::to_bytes;
use axum::http::header::CONTENT_TYPE;
use axum::http::StatusCode;
use serde_json::json;
use std::path::{Path, PathBuf};
use uuid::Uuid;

use crate::auth::flow_tests::{api_key, bearer_req, body_json, harness, json_req, send, Harness};

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("dokk-wf-http-{}", Uuid::now_v7().simple()));
        std::fs::create_dir_all(&path).unwrap();
        Self(std::fs::canonicalize(&path).unwrap())
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write(dir: &Path, relative: &str, content: &[u8]) {
    let target = dir.join(relative);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(target, content).unwrap();
}

async fn create_workspace(h: &Harness, key: &str, path: &str) -> String {
    let resp = send(
        &h.app,
        bearer_req(
            "POST",
            "/api/v1/workspaces",
            key,
            Some(json!({ "path": path })),
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    body_json(resp).await["workspace"]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn body_bytes(resp: axum::response::Response) -> Vec<u8> {
    to_bytes(resp.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap()
        .to_vec()
}

#[tokio::test]
async fn http_workspace_files_owner_other_and_unauth_flow() {
    let h = harness();
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    let owner_key = api_key(&h, owner).await;
    let other_key = api_key(&h, other).await;

    let dir = TempDir::new();
    write(dir.path(), "hello.txt", b"hello\nworld");
    write(dir.path(), "sub/nested.txt", b"abc");
    let ws = create_workspace(&h, &owner_key, &dir.path().to_string_lossy()).await;

    let list_uri = format!("/api/v1/workspaces/{ws}/files");
    let stat_uri = format!("/api/v1/workspaces/{ws}/file/stat?path=hello.txt");
    let text_uri = format!("/api/v1/workspaces/{ws}/file/text?path=hello.txt");
    let raw_uri = format!("/api/v1/workspaces/{ws}/file/raw?path=hello.txt");
    let search_uri = format!("/api/v1/workspaces/{ws}/files/search");

    // Owner happy paths.
    let list = send(&h.app, bearer_req("GET", &list_uri, &owner_key, None)).await;
    assert_eq!(list.status(), StatusCode::OK);
    let listing = body_json(list).await;
    assert_eq!(listing["path"], json!(""));
    let names: Vec<String> = listing["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(names, vec!["hello.txt", "sub"]);

    let stat = send(&h.app, bearer_req("GET", &stat_uri, &owner_key, None)).await;
    assert_eq!(stat.status(), StatusCode::OK);
    let stat_body = body_json(stat).await;
    assert_eq!(stat_body["kind"], json!("file"));
    assert_eq!(stat_body["bytes"], json!(11));

    let text = send(&h.app, bearer_req("GET", &text_uri, &owner_key, None)).await;
    assert_eq!(text.status(), StatusCode::OK);
    let text_body = body_json(text).await;
    assert_eq!(text_body["text"], json!("hello\nworld"));
    assert_eq!(text_body["eof"], json!(true));

    let raw = send(&h.app, bearer_req("GET", &raw_uri, &owner_key, None)).await;
    assert_eq!(raw.status(), StatusCode::OK);
    assert_eq!(
        raw.headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok()),
        Some("application/octet-stream")
    );
    assert_eq!(body_bytes(raw).await, b"hello\nworld".to_vec());

    let search = send(
        &h.app,
        bearer_req(
            "POST",
            &search_uri,
            &owner_key,
            Some(json!({ "query": "hello" })),
        ),
    )
    .await;
    assert_eq!(search.status(), StatusCode::OK);
    let search_body = body_json(search).await;
    assert_eq!(search_body["matches"].as_array().unwrap().len(), 1);

    // Other user → 404 (no existence leak).
    for uri in [&list_uri, &stat_uri, &text_uri, &raw_uri] {
        let resp = send(&h.app, bearer_req("GET", uri, &other_key, None)).await;
        assert_eq!(resp.status(), StatusCode::NOT_FOUND, "{uri}");
    }
    let resp = send(
        &h.app,
        bearer_req(
            "POST",
            &search_uri,
            &other_key,
            Some(json!({ "query": "hello" })),
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    // Unauthenticated → 401.
    let resp = send(&h.app, json_req("GET", &list_uri, json!({}))).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    let resp = send(&h.app, json_req("GET", &stat_uri, json!({}))).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // Bad params → 400 (offset must be at least 1).
    let resp = send(
        &h.app,
        bearer_req("GET", &format!("{text_uri}&offset=0"), &owner_key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // Absolute path outside the workspace → 403.
    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/workspaces/{ws}/file/stat?path=/etc/passwd"),
            &owner_key,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn http_bad_uuid_is_400() {
    let h = harness();
    let owner = Uuid::now_v7();
    let key = api_key(&h, owner).await;
    let resp = send(
        &h.app,
        bearer_req("GET", "/api/v1/workspaces/not-a-uuid/files", &key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}
