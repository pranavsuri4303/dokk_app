//! Handler contract tests for `/api/v1/files` (shape vs
//! `docs/api/domains/files.json`) plus the shared flow-test harness; the
//! multi-step flows live in `flow_more_tests.rs`.
#![allow(clippy::unwrap_used)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use axum::body::Body;
use axum::http::{header::CONTENT_TYPE, Request, StatusCode};
use axum::Router;
use serde_json::{json, Value};

use crate::app::{build_router, AppState, StoreSet};
use crate::auth::flow_tests::{bearer_req, body_json, send, signin, signup};
use crate::infra::{
    MockApiKeyStore, MockChatStore, MockConfigStore, MockCredentialStore, MockFileStore,
    MockFolderStore, MockMessageStore, MockModelStore, MockPinStore, MockSessionStore,
    MockUserStore,
};
use crate::store::FileStore;

const TEST_SECRET: &str = "test-secret-key-for-jwt-encoding-at-least-256-bits-long!!";
pub(super) const BOUNDARY: &str = "dokkTestBoundary7MA4YWxkTrZu0gW";
const HELLO_SHA256: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

pub(super) struct FilesHarness {
    pub(super) app: Router,
    pub(super) state: AppState,
    pub(super) files: Arc<MockFileStore>,
    pub(super) configs: Arc<MockConfigStore>,
    pub(super) signup_enabled: Arc<AtomicBool>,
}

pub(super) fn files_harness() -> FilesHarness {
    let signup_enabled = Arc::new(AtomicBool::new(true));
    let files = Arc::new(MockFileStore::default());
    let configs = Arc::new(MockConfigStore::default());
    let state = AppState {
        stores: Arc::new(StoreSet {
            users: Arc::new(MockUserStore::default()),
            credentials: Arc::new(MockCredentialStore::default()),
            sessions: Arc::new(MockSessionStore::default()),
            api_keys: Arc::new(MockApiKeyStore::default()),
            chats: Arc::new(MockChatStore::default()),
            folders: Arc::new(MockFolderStore::default()),
            messages: Arc::new(MockMessageStore::default()),
            models: Arc::new(MockModelStore::default()),
            pins: Arc::new(MockPinStore::default()),
            files: files.clone(),
            connections: Arc::new(crate::infra::MockConnectionStore::default()),
            configs: configs.clone(),
            groups: Arc::new(crate::infra::MockGroupStore::default()),
            access_grants: Arc::new(crate::infra::MockAccessGrantStore::default()),
            knowledge: Arc::new(crate::infra::MockKnowledgeStore::new(Arc::new(
                crate::infra::MockAccessGrantStore::default(),
            ))),
            knowledge_chunks: Arc::new(crate::infra::MockKnowledgeChunkStore::default()),
            realtime: Arc::new(crate::infra::MockRealtimeHandle::default()),
            session_events: Arc::new(crate::infra::MockEventLogStore::default()),
            approvals: Arc::new(crate::infra::MockApprovalStore::default()),
            mcp: Arc::new(crate::infra::MockMcpServerStore::default()),
            workspaces: Arc::new(crate::infra::MockWorkspaceStore::default()),
            search: Arc::new(crate::infra::MockSessionSearchStore::default()),
            compactions: Arc::new(crate::infra::MockCompactionStore::default()),
            aux_models: Arc::new(crate::infra::MockAuxModelStore::default()),
            prompts: Arc::new(crate::infra::MockPromptStore::default()),
            tools: Arc::new(crate::infra::MockToolServerStore::default()),
        }),
        jwt_secret: TEST_SECRET.into(),
        default_user_role: "pending".into(),
        signup_enabled: signup_enabled.clone(),
        openai_provider: None,
        ollama_provider: None,
    };
    FilesHarness {
        app: build_router(state.clone()),
        state,
        files,
        configs,
        signup_enabled,
    }
}

/// Sign up (first signup = admin, later ones pending) and return a bearer token.
pub(super) async fn user_token(h: &FilesHarness, email: &str) -> String {
    h.signup_enabled.store(true, Ordering::SeqCst);
    let (status, _, _) = signup(&h.app, email).await;
    assert_eq!(status, StatusCode::OK);
    let (status, body, _) = signin(&h.app, email, "testpass123").await;
    assert_eq!(status, StatusCode::OK);
    body["token"].as_str().unwrap().to_string()
}

pub(super) fn multipart_body(filename: &str, content: &[u8], metadata: Option<&str>) -> Vec<u8> {
    let mut body = Vec::new();
    if let Some(meta) = metadata {
        body.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"metadata\"\r\n\r\n{meta}\r\n"
            )
            .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: text/plain\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(content);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    body
}

pub(super) fn upload_req(uri: &str, token: &str, filename: &str, content: &[u8]) -> Request<Body> {
    multipart_request(uri, Some(token), filename, content, None)
}

pub(super) fn multipart_request(
    uri: &str,
    token: Option<&str>,
    filename: &str,
    content: &[u8],
    metadata: Option<&str>,
) -> Request<Body> {
    let builder = Request::builder().method("POST").uri(uri).header(
        CONTENT_TYPE,
        format!("multipart/form-data; boundary={BOUNDARY}"),
    );
    let builder = match token {
        Some(t) => builder.header("Authorization", format!("Bearer {t}")),
        None => builder,
    };
    builder
        .body(Body::from(multipart_body(filename, content, metadata)))
        .unwrap()
}

pub(super) async fn raw_body(resp: axum::response::Response) -> String {
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Upload helper returning the created file's JSON (asserts 200).
pub(super) async fn upload(
    h: &FilesHarness,
    token: &str,
    uri: &str,
    name: &str,
    content: &[u8],
) -> Value {
    let resp = send(&h.app, upload_req(uri, token, name, content)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    body_json(resp).await
}

// ── Handler contract tests (shape vs docs/api/domains/files.json) ────────

#[tokio::test]
async fn contract_upload_process_false_shape() {
    let h = files_harness();
    let token = user_token(&h, "a@test.local").await;
    let resp = send(
        &h.app,
        upload_req(
            "/api/v1/files/?process=false",
            &token,
            "notes.txt",
            b"hello",
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let f = body_json(resp).await;
    assert_eq!(f["filename"], "notes.txt");
    assert_eq!(f["hash"], HELLO_SHA256);
    assert!(
        f.get("status").is_none(),
        "process=false has no status key: {f}"
    );
    assert_eq!(f["data"]["status"], "pending");
    assert_eq!(f["meta"]["name"], "notes.txt");
    assert_eq!(f["meta"]["content_type"], "text/plain");
    assert_eq!(f["meta"]["size"], 5);
    assert_eq!(f["meta"]["file_hash"], HELLO_SHA256);
    assert_eq!(f["meta"]["data"], json!({}));
    // Timestamps are Unix SECONDS (not ms).
    let now = chrono::Utc::now().timestamp();
    let created = f["created_at"].as_i64().unwrap();
    assert!((now - created).abs() < 30, "created_at {created} vs {now}");
    assert!(f["updated_at"].as_i64().is_some());
    assert!(uuid::Uuid::parse_str(f["id"].as_str().unwrap()).is_ok());
}

#[tokio::test]
async fn contract_upload_process_true_and_status_endpoints() {
    let h = files_harness();
    let token = user_token(&h, "a@test.local").await;
    let f = upload(&h, &token, "/api/v1/files/", "notes.txt", b"hello").await;
    assert_eq!(f["status"], true);
    assert_eq!(f["data"]["status"], "completed");
    assert_eq!(f["data"]["content"], "hello");
    assert!(
        f["meta"].get("content").is_none(),
        "wire meta omits extracted content: {f}"
    );
    let id = f["id"].as_str().unwrap();
    let uuid = uuid::Uuid::parse_str(id).unwrap();
    assert_eq!(
        h.files.get_file_blob(uuid).await.unwrap().as_deref(),
        Some(&b"hello"[..])
    );

    let resp = send(
        &h.app,
        bearer_req("GET", &format!("/api/v1/files/{id}"), &token, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let detail = body_json(resp).await;
    assert_eq!(detail["full_text"], true);
    assert_eq!(detail["data"]["content"], "hello");
    assert!(detail["meta"].get("content").is_none());
    assert!(detail["path"].is_null());
    assert_eq!(detail["filename"], "notes.txt");

    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/files/{id}/process/status"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        body_json(resp).await,
        json!({"status": "completed", "error": null})
    );

    // SSE stream: terminal file emits one frame and closes.
    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/files/{id}/process/status?stream=true"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let ctype = resp
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    assert!(ctype.starts_with("text/event-stream"), "{ctype}");
    let body = raw_body(resp).await;
    assert!(body.contains("data: "), "{body}");
    assert!(body.contains("\"status\":\"completed\""), "{body}");
}

#[tokio::test]
async fn contract_list_and_search_shapes() {
    let h = files_harness();
    let token = user_token(&h, "a@test.local").await;
    upload(
        &h,
        &token,
        "/api/v1/files/?process=false",
        "notes.txt",
        b"a",
    )
    .await;
    upload(
        &h,
        &token,
        "/api/v1/files/?process=false",
        "report.pdf",
        b"b",
    )
    .await;

    let resp = send(&h.app, bearer_req("GET", "/api/v1/files/", &token, None)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let list = body_json(resp).await;
    assert_eq!(list["total"], 2);
    assert_eq!(list["items"].as_array().unwrap().len(), 2);
    assert_eq!(list["items"][0]["filename"], "report.pdf");

    let resp = send(
        &h.app,
        bearer_req("GET", "/api/v1/files/?content=false", &token, None),
    )
    .await;
    assert!(body_json(resp).await["items"][0]["data"].is_null());

    // Canonical slashless form is served too.
    let resp = send(&h.app, bearer_req("GET", "/api/v1/files", &token, None)).await;
    assert_eq!(resp.status(), StatusCode::OK);

    let resp = send(
        &h.app,
        bearer_req("GET", "/api/v1/files/search?filename=*.txt", &token, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let hits = body_json(resp).await;
    assert_eq!(hits.as_array().unwrap().len(), 1);
    assert_eq!(hits[0]["filename"], "notes.txt");
    assert_eq!(hits[0]["data"]["status"], "pending");

    let resp = send(
        &h.app,
        bearer_req("GET", "/api/v1/files/search?filename=*.md", &token, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    let err = body_json(resp).await;
    assert!(err["error"]
        .as_str()
        .unwrap()
        .contains("No files found matching the pattern."));

    let resp = send(
        &h.app,
        bearer_req("GET", "/api/v1/files/user/search", &token, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let mine = body_json(resp).await;
    assert_eq!(mine.as_array().unwrap().len(), 2);
    // user/search defaults content=false.
    assert!(mine[0]["data"].is_null());

    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            "/api/v1/files/user/search?filename=*.pdf&content=true",
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(body_json(resp).await.as_array().unwrap().len(), 1);

    let resp = send(
        &h.app,
        bearer_req("GET", "/api/v1/files/count", &token, None),
    )
    .await;
    assert_eq!(body_json(resp).await, 2);
    let resp = send(
        &h.app,
        bearer_req("GET", "/api/v1/files/user/count", &token, None),
    )
    .await;
    assert_eq!(body_json(resp).await, 2);
}

#[tokio::test]
async fn contract_rename_and_delete_shapes() {
    let h = files_harness();
    let token = user_token(&h, "a@test.local").await;
    let id = upload(&h, &token, "/api/v1/files/?process=false", "a.txt", b"x").await["id"]
        .as_str()
        .unwrap()
        .to_string();

    let resp = send(
        &h.app,
        bearer_req(
            "POST",
            &format!("/api/v1/files/{id}/rename"),
            &token,
            Some(json!({"filename": "b.txt"})),
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let renamed = body_json(resp).await;
    assert_eq!(renamed["filename"], "b.txt");
    assert_eq!(renamed["meta"]["name"], "b.txt");

    let resp = send(
        &h.app,
        bearer_req("DELETE", &format!("/api/v1/files/{id}"), &token, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        body_json(resp).await,
        json!({"message": "File deleted successfully"})
    );

    let resp = send(
        &h.app,
        bearer_req("GET", &format!("/api/v1/files/{id}"), &token, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn flow_content_routes_require_auth() {
    let h = files_harness();
    let token = user_token(&h, "a@test.local").await;
    let id = upload(&h, &token, "/api/v1/files/?process=false", "a.txt", b"x").await["id"]
        .as_str()
        .unwrap()
        .to_string();
    for (method, uri) in [
        ("GET", "/api/v1/files/".to_string()),
        ("GET", "/api/v1/files/count".to_string()),
        ("DELETE", "/api/v1/files/all".to_string()),
        ("GET", format!("/api/v1/files/{id}")),
        ("GET", format!("/api/v1/files/{id}/data/content")),
        ("GET", format!("/api/v1/files/{id}/content")),
        ("GET", format!("/api/v1/files/{id}/content/a.txt")),
        ("GET", format!("/api/v1/files/{id}/content/html")),
        ("POST", format!("/api/v1/files/{id}/data/content/update")),
    ] {
        let req = Request::builder()
            .method(method)
            .uri(&uri)
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            send(&h.app, req).await.status(),
            StatusCode::UNAUTHORIZED,
            "{uri}"
        );
    }
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/files/")
        .header(
            CONTENT_TYPE,
            format!("multipart/form-data; boundary={BOUNDARY}"),
        )
        .body(Body::from(multipart_body("a.txt", b"x", None)))
        .unwrap();
    assert_eq!(send(&h.app, req).await.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn flow_full_text_respects_configured_threshold() {
    let h = files_harness();
    h.configs
        .insert("rag.full_context_char_threshold", json!(5));
    let token = user_token(&h, "a@test.local").await;
    let f = upload(&h, &token, "/api/v1/files/", "a.txt", b"123456").await;
    let id = f["id"].as_str().unwrap();
    let detail = body_json(
        send(
            &h.app,
            bearer_req("GET", &format!("/api/v1/files/{id}"), &token, None),
        )
        .await,
    )
    .await;
    assert_eq!(detail["full_text"], false, "6 chars > threshold 5");
    h.configs
        .insert("rag.full_context_char_threshold", json!(6));
    let detail = body_json(
        send(
            &h.app,
            bearer_req("GET", &format!("/api/v1/files/{id}"), &token, None),
        )
        .await,
    )
    .await;
    assert_eq!(detail["full_text"], true);
}
