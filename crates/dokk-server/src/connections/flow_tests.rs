//! Handler contract + flow integration tests for `/api/v1/connections` against
//! `build_router` with mock stores (`tower::ServiceExt::oneshot`).
#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::doc_markdown,
    clippy::assert_is_empty
)]
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Once};

use axum::http::StatusCode;
use axum::Router;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::app::{build_router, AppState, StoreSet};
use crate::auth::flow_tests::{bearer_req, body_json, json_req, send, signin, signup, TEST_SECRET};
use crate::auth::sessions_types::sha256_hex;
use crate::infra::{
    MockApiKeyStore, MockChatStore, MockConnectionStore, MockCredentialStore, MockFolderStore,
    MockMessageStore, MockModelStore, MockPinStore, MockSessionStore, MockUserStore,
};
use crate::store::ConnectionStore;

/// base64 of 32 fixed bytes, used to exercise the encrypt-at-rest path.
const TEST_ENC_KEY: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=";
static ENC_ONCE: Once = Once::new();

/// Set `DOKK_ENCRYPTION_KEY` once per test process so key-supplying tests can
/// encrypt; config.rs tests cover the missing/invalid cases on the pure parser.
fn ensure_encryption_key() {
    ENC_ONCE.call_once(|| {
        std::env::set_var("DOKK_ENCRYPTION_KEY", TEST_ENC_KEY);
    });
}

struct ConnHarness {
    app: Router,
    connections: Arc<MockConnectionStore>,
}

fn harness() -> ConnHarness {
    let connections = Arc::new(MockConnectionStore::default());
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
            connections: connections.clone(),
            files: Arc::new(crate::infra::MockFileStore::default()),
            configs: Arc::new(crate::infra::MockConfigStore::default()),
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
        signup_enabled: Arc::new(AtomicBool::new(true)),
        openai_provider: None,
        ollama_provider: None,
    };
    ConnHarness {
        app: build_router(state),
        connections,
    }
}

async fn user_token(app: &Router, email: &str) -> String {
    signup(app, email).await;
    let (_, body, _) = signin(app, email, "testpass123").await;
    body["token"].as_str().unwrap().to_string()
}

fn create_req(token: &str, body: Value) -> axum::http::Request<axum::body::Body> {
    bearer_req("POST", "/api/v1/connections", token, Some(body))
}

fn assert_rfc3339(value: &Value) {
    let ts = value.as_str().expect("timestamp must be a string");
    assert!(ts.contains('T'), "timestamp must be RFC3339: {ts}");
    assert!(
        ts.ends_with('Z') || ts.contains('+'),
        "timestamp must carry timezone: {ts}"
    );
}

// ── handler contract tests ─────────────────────────────────────────────

#[tokio::test]
async fn connections_require_auth() {
    let h = harness();
    let id = Uuid::now_v7();
    let reqs = [
        json_req("GET", "/api/v1/connections", json!({})),
        json_req(
            "POST",
            "/api/v1/connections",
            json!({"kind": "openai", "url": "https://api.openai.com/v1"}),
        ),
        json_req("GET", &format!("/api/v1/connections/{id}"), json!({})),
        json_req(
            "POST",
            &format!("/api/v1/connections/{id}/update"),
            json!({"url": "https://x"}),
        ),
        json_req("DELETE", &format!("/api/v1/connections/{id}"), json!({})),
    ];
    for req in reqs {
        assert_eq!(send(&h.app, req).await.status(), StatusCode::UNAUTHORIZED);
    }
}

#[tokio::test]
async fn create_connection_response_matches_contract() {
    ensure_encryption_key();
    let h = harness();
    let token = user_token(&h.app, "a@test.local").await;
    let resp = send(
        &h.app,
        create_req(
            &token,
            json!({
                "kind": "openai",
                "url": "https://api.openai.com/v1",
                "key": "sk-test-secret-value",
                "config": {"prefix_id": "oai"}
            }),
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;

    let mut keys: Vec<_> = body
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "config",
            "created_at",
            "has_key",
            "id",
            "key_hint",
            "kind",
            "updated_at",
            "url",
            "user_id"
        ]
    );
    assert_eq!(body["kind"], "openai");
    assert_eq!(body["url"], "https://api.openai.com/v1");
    assert_eq!(body["config"]["prefix_id"], "oai");
    assert_eq!(body["has_key"], true);
    assert_eq!(body["key_hint"], "••••alue");
    assert_rfc3339(&body["created_at"]);
    assert_rfc3339(&body["updated_at"]);
    let serialized = body.to_string();
    assert!(!serialized.contains("sk-test-secret-value"), "{serialized}");
    assert!(!serialized.contains("key_hash"), "{serialized}");
    assert!(!serialized.contains("key_ciphertext"), "{serialized}");
}

#[tokio::test]
async fn create_connection_minimal_defaults() {
    let h = harness();
    let token = user_token(&h.app, "a@test.local").await;
    let resp = send(
        &h.app,
        create_req(
            &token,
            json!({"kind": "ollama", "url": "  http://localhost:11434  "}),
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(body["url"], "http://localhost:11434");
    assert_eq!(body["has_key"], false);
    assert!(body["config"].is_null());
    assert!(body.as_object().unwrap().contains_key("config"));
}

#[tokio::test]
async fn create_connection_rejects_bad_input() {
    let h = harness();
    let token = user_token(&h.app, "a@test.local").await;
    let bad_bodies = [
        json!({"kind": "anthropic", "url": "https://api.anthropic.com"}),
        json!({"kind": "OpenAI", "url": "https://api.openai.com/v1"}),
        json!({"kind": "openai", "url": "   "}),
        json!({"kind": "openai", "url": "https://x", "config": "not-an-object"}),
        json!({"kind": "mcp", "url": "https://mcp.example.com", "config": [1, 2]}),
    ];
    for body in bad_bodies {
        let resp = send(&h.app, create_req(&token, body)).await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }
}

#[tokio::test]
async fn create_duplicate_connection_conflicts() {
    let h = harness();
    let token = user_token(&h.app, "a@test.local").await;
    let first = send(
        &h.app,
        create_req(
            &token,
            json!({"kind": "openai", "url": "https://api.openai.com/v1"}),
        ),
    )
    .await;
    assert_eq!(first.status(), StatusCode::OK);

    let dup = send(
        &h.app,
        create_req(
            &token,
            json!({"kind": "openai", "url": "https://api.openai.com/v1"}),
        ),
    )
    .await;
    assert_eq!(dup.status(), StatusCode::CONFLICT);

    let other_kind = send(
        &h.app,
        create_req(
            &token,
            json!({"kind": "mcp", "url": "https://api.openai.com/v1"}),
        ),
    )
    .await;
    assert_eq!(other_kind.status(), StatusCode::OK);
}

#[tokio::test]
async fn get_missing_connection_returns_404() {
    let h = harness();
    let token = user_token(&h.app, "a@test.local").await;
    let req = bearer_req(
        "GET",
        &format!("/api/v1/connections/{}", Uuid::now_v7()),
        &token,
        None,
    );
    assert_eq!(send(&h.app, req).await.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn update_and_delete_connection_contract() {
    ensure_encryption_key();
    let h = harness();
    let token = user_token(&h.app, "a@test.local").await;
    let created = body_json(
        send(
            &h.app,
            create_req(
                &token,
                json!({
                    "kind": "openai",
                    "url": "https://api.openai.com/v1",
                    "key": "first-key",
                    "config": {"a": 1}
                }),
            ),
        )
        .await,
    )
    .await;
    let id = created["id"].as_str().unwrap();

    let update = bearer_req(
        "POST",
        &format!("/api/v1/connections/{id}/update"),
        &token,
        Some(json!({"url": "https://proxy.example/v1", "config": {"b": 2}})),
    );
    let resp = send(&h.app, update).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let updated = body_json(resp).await;
    assert_eq!(updated["url"], "https://proxy.example/v1");
    assert_eq!(updated["config"]["b"], 2);
    assert_eq!(updated["has_key"], true, "omitted key stays unchanged");

    let clear = bearer_req(
        "POST",
        &format!("/api/v1/connections/{id}/update"),
        &token,
        Some(json!({"key": ""})),
    );
    let cleared = body_json(send(&h.app, clear).await).await;
    assert_eq!(cleared["has_key"], false);

    let delete = bearer_req("DELETE", &format!("/api/v1/connections/{id}"), &token, None);
    let resp = send(&h.app, delete).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await, true);

    let get = bearer_req("GET", &format!("/api/v1/connections/{id}"), &token, None);
    assert_eq!(send(&h.app, get).await.status(), StatusCode::NOT_FOUND);
    let delete_again = bearer_req("DELETE", &format!("/api/v1/connections/{id}"), &token, None);
    assert_eq!(
        send(&h.app, delete_again).await.status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn update_connection_validation_and_conflict() {
    let h = harness();
    let token = user_token(&h.app, "a@test.local").await;
    let one = body_json(
        send(
            &h.app,
            create_req(
                &token,
                json!({"kind": "openai", "url": "https://one.example/v1"}),
            ),
        )
        .await,
    )
    .await;
    let id = one["id"].as_str().unwrap();
    let _ = send(
        &h.app,
        create_req(
            &token,
            json!({"kind": "openai", "url": "https://two.example/v1"}),
        ),
    )
    .await;

    for body in [
        json!({"url": "  "}),
        json!({"config": "nope"}),
        json!({"config": [1]}),
        json!({"url": "https://two.example/v1"}),
    ] {
        let req = bearer_req(
            "POST",
            &format!("/api/v1/connections/{id}/update"),
            &token,
            Some(body.clone()),
        );
        let expected = if body.get("url") == Some(&json!("https://two.example/v1")) {
            StatusCode::CONFLICT
        } else {
            StatusCode::BAD_REQUEST
        };
        assert_eq!(send(&h.app, req).await.status(), expected, "{body}");
    }
}

// ── flow integration tests ─────────────────────────────────────────────

#[tokio::test]
async fn flow_connection_lifecycle_key_hashed_at_rest() {
    ensure_encryption_key();
    let h = harness();
    let token = user_token(&h.app, "a@test.local").await;
    let secret = "provider-secret-token-123";

    let created = body_json(
        send(
            &h.app,
            create_req(
                &token,
                json!({
                    "kind": "openai",
                    "url": "https://api.openai.com/v1",
                    "key": secret,
                    "config": {"prefix_id": "oai"}
                }),
            ),
        )
        .await,
    )
    .await;
    let id = Uuid::parse_str(created["id"].as_str().unwrap()).unwrap();

    let stored = h.connections.get_connection(id).await.unwrap().unwrap();
    assert_eq!(
        stored.key_hash.as_deref(),
        Some(sha256_hex(secret).as_str())
    );
    assert_ne!(stored.key_hash.as_deref(), Some(secret));
    let ciphertext = stored.key_ciphertext.as_deref().unwrap().to_string();
    assert!(ciphertext.starts_with("v1:"));
    assert_ne!(ciphertext, secret);
    assert_eq!(stored.key_hint.as_deref(), Some("••••-123"));

    let list = body_json(
        send(
            &h.app,
            bearer_req("GET", "/api/v1/connections", &token, None),
        )
        .await,
    )
    .await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert!(!list.to_string().contains(secret));

    let get = body_json(
        send(
            &h.app,
            bearer_req("GET", &format!("/api/v1/connections/{id}"), &token, None),
        )
        .await,
    )
    .await;
    assert_eq!(get["id"], created["id"]);
    assert!(!get.to_string().contains(secret));

    let next_secret = "rotated-secret-456";
    let update = bearer_req(
        "POST",
        &format!("/api/v1/connections/{id}/update"),
        &token,
        Some(json!({"url": "https://api.openai.com/v2", "key": next_secret})),
    );
    let resp = send(&h.app, update).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(!body_json(resp).await.to_string().contains(next_secret));
    let rotated = h.connections.get_connection(id).await.unwrap().unwrap();
    assert_eq!(
        rotated.key_hash.as_deref(),
        Some(sha256_hex(next_secret).as_str())
    );
    assert!(rotated
        .key_ciphertext
        .as_deref()
        .unwrap()
        .starts_with("v1:"));
    assert_ne!(rotated.key_ciphertext.as_deref(), Some(ciphertext.as_str()));
    assert_eq!(rotated.key_hint.as_deref(), Some("••••-456"));

    let del = send(
        &h.app,
        bearer_req("DELETE", &format!("/api/v1/connections/{id}"), &token, None),
    )
    .await;
    assert_eq!(del.status(), StatusCode::OK);
    let list = body_json(
        send(
            &h.app,
            bearer_req("GET", "/api/v1/connections", &token, None),
        )
        .await,
    )
    .await;
    assert!(list.as_array().unwrap().is_empty());
}
