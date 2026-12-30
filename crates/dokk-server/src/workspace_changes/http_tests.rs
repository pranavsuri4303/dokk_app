//! Workspace-changes HTTP wire tests (auth harness; mock stores + real git repos).
#![allow(missing_docs, clippy::assert_is_empty)]

use axum::http::StatusCode;
use serde_json::json;
use uuid::Uuid;

use crate::auth::flow_tests::{api_key, bearer_req, body_json, harness, json_req, send, Harness};

use super::test_support::{git, git_init, write, TempDir};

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

#[tokio::test]
async fn http_changes_owner_foreign_and_unauth_flow() {
    let h = harness();
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    let owner_key = api_key(&h, owner).await;
    let other_key = api_key(&h, other).await;

    let dir = TempDir::new();
    git_init(dir.path());
    write(dir.path(), "a.txt", b"one\n");
    git(dir.path(), &["add", "a.txt"]);
    git(dir.path(), &["commit", "-qm", "init"]);
    write(dir.path(), "a.txt", b"one\ntwo\n");
    let ws = create_workspace(&h, &owner_key, &dir.path().to_string_lossy()).await;

    let changes_uri = format!("/api/v1/workspaces/{ws}/changes");
    let diff_uri = format!("/api/v1/workspaces/{ws}/changes/diff?path=a.txt");

    // Owner: list shows the modified file and its git facts.
    let resp = send(&h.app, bearer_req("GET", &changes_uri, &owner_key, None)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(body["git"], json!(true));
    assert_eq!(body["files"][0]["path"], json!("a.txt"));
    assert_eq!(body["files"][0]["status"], json!("modified"));

    // Owner: diff returns the unified diff text.
    let resp = send(&h.app, bearer_req("GET", &diff_uri, &owner_key, None)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(body["path"], json!("a.txt"));
    assert!(body["diff"].as_str().unwrap().contains("+two"));

    // Foreign user → 404 without leaking existence.
    let resp = send(&h.app, bearer_req("GET", &changes_uri, &other_key, None)).await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    let resp = send(&h.app, bearer_req("GET", &diff_uri, &other_key, None)).await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    // Unauthenticated → 401.
    let resp = send(&h.app, json_req("GET", &changes_uri, json!({}))).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn http_diff_traversal_and_bad_uuid() {
    let h = harness();
    let owner = Uuid::now_v7();
    let key = api_key(&h, owner).await;

    let dir = TempDir::new();
    git_init(dir.path());
    write(dir.path(), "a.txt", b"one\n");
    git(dir.path(), &["add", "a.txt"]);
    git(dir.path(), &["commit", "-qm", "init"]);
    let ws = create_workspace(&h, &key, &dir.path().to_string_lossy()).await;

    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/workspaces/{ws}/changes/diff?path=/etc/passwd"),
            &key,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    let resp = send(
        &h.app,
        bearer_req("GET", "/api/v1/workspaces/not-a-uuid/changes", &key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}
