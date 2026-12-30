//! HTTP flow tests for aux-model catalog validation and route lookup
//! (`tower::ServiceExt::oneshot` against `build_router`; mock stores, no network).
#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use chrono::Utc;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::app::{build_router, AppState, StoreSet};
use crate::auth::flow_tests::{bearer_req, body_json, send, TEST_SECRET};
use crate::infra::{
    MockAccessGrantStore, MockApiKeyStore, MockApprovalStore, MockAuxModelStore, MockChatStore,
    MockCompactionStore, MockConfigStore, MockConnectionStore, MockCredentialStore,
    MockEventLogStore, MockFileStore, MockFolderStore, MockGroupStore, MockKnowledgeChunkStore,
    MockKnowledgeStore, MockMcpServerStore, MockMessageStore, MockModelStore, MockPinStore,
    MockPromptStore, MockRealtimeHandle, MockSessionSearchStore, MockSessionStore,
    MockToolServerStore, MockUserStore, MockWorkspaceStore,
};
use crate::store::{ApiKeyRecord, AuxModelStore, ModelRecord};

struct AuxHarness {
    app: Router,
    models: Arc<MockModelStore>,
    aux_models: Arc<MockAuxModelStore>,
    api_keys: Arc<MockApiKeyStore>,
}

fn harness() -> AuxHarness {
    let models = Arc::new(MockModelStore::default());
    let aux_models = Arc::new(MockAuxModelStore::default());
    let api_keys = Arc::new(MockApiKeyStore::default());
    let access_grants = Arc::new(MockAccessGrantStore::default());
    let state = AppState {
        stores: Arc::new(StoreSet {
            users: Arc::new(MockUserStore::default()),
            credentials: Arc::new(MockCredentialStore::default()),
            sessions: Arc::new(MockSessionStore::default()),
            api_keys: api_keys.clone(),
            chats: Arc::new(MockChatStore::default()),
            folders: Arc::new(MockFolderStore::default()),
            messages: Arc::new(MockMessageStore::default()),
            models: models.clone(),
            pins: Arc::new(MockPinStore::default()),
            prompts: Arc::new(MockPromptStore::default()),
            tools: Arc::new(MockToolServerStore::default()),
            files: Arc::new(MockFileStore::default()),
            connections: Arc::new(MockConnectionStore::default()),
            configs: Arc::new(MockConfigStore::default()),
            groups: Arc::new(MockGroupStore::default()),
            access_grants: access_grants.clone(),
            knowledge: Arc::new(MockKnowledgeStore::new(access_grants)),
            knowledge_chunks: Arc::new(MockKnowledgeChunkStore::default()),
            realtime: Arc::new(MockRealtimeHandle::default()),
            session_events: Arc::new(MockEventLogStore::default()),
            approvals: Arc::new(MockApprovalStore::default()),
            mcp: Arc::new(MockMcpServerStore::default()),
            workspaces: Arc::new(MockWorkspaceStore::default()),
            search: Arc::new(MockSessionSearchStore::default()),
            compactions: Arc::new(MockCompactionStore::default()),
            aux_models: aux_models.clone(),
        }),
        jwt_secret: TEST_SECRET.into(),
        default_user_role: "pending".into(),
        signup_enabled: Arc::new(AtomicBool::new(true)),
        openai_provider: None,
        ollama_provider: None,
    };
    AuxHarness {
        app: build_router(state),
        models,
        aux_models,
        api_keys,
    }
}

async fn api_key(h: &AuxHarness, user: Uuid) -> String {
    let key = format!("sk-test-{}", Uuid::now_v7().simple());
    h.api_keys
        .insert(ApiKeyRecord {
            id: Uuid::now_v7(),
            user_id: user,
            key_hash: crate::auth::sessions_types::sha256_hex(&key),
            hint: Some("test".into()),
            name: Some("flow test".into()),
            expires_at: None,
            last_used_at: None,
            revoked_at: None,
            created_at: Utc::now(),
        })
        .await;
    key
}

async fn seed_model(models: &MockModelStore, id: &str, user: Option<Uuid>, base: Option<&str>) {
    let now = Utc::now();
    models
        .insert(ModelRecord {
            id: id.into(),
            user_id: user,
            base_model_id: base.map(str::to_string),
            name: id.into(),
            meta: None,
            params: None,
            is_active: true,
            created_at: now,
            updated_at: now,
        })
        .await;
}

async fn route_body(h: &AuxHarness, key: &str) -> Vec<Value> {
    let listed = send(&h.app, bearer_req("GET", "/api/v1/aux-models", key, None)).await;
    assert_eq!(listed.status(), StatusCode::OK);
    body_json(listed).await.as_array().unwrap().clone()
}

#[tokio::test]
async fn aux_model_http_put_get_flow_with_catalog_and_negative_paths() {
    let h = harness();
    let owner = Uuid::now_v7();
    let key = api_key(&h, owner).await;
    seed_model(&h.models, "gpt-4.1", None, None).await;
    seed_model(&h.models, "owned-model", Some(owner), Some("ollama:qwen")).await;
    seed_model(&h.models, "hidden-model", Some(Uuid::now_v7()), None).await;

    // Exact route against a global model with a supported explicit effort.
    let saved = send(
        &h.app,
        bearer_req(
            "PUT",
            "/api/v1/aux-models/session-title",
            &key,
            Some(json!({
                "model": {"provider": "openai", "model": "gpt-4.1"},
                "reasoningEffort": "high",
            })),
        ),
    )
    .await;
    assert_eq!(saved.status(), StatusCode::OK);
    assert_eq!(
        body_json(saved).await,
        json!({
            "task": "session-title",
            "model": {"provider": "openai", "model": "gpt-4.1"},
            "reasoningEffort": "high",
        })
    );

    // Owned model route, matched through the provider-prefixed base suffix.
    let owned_resp = send(
        &h.app,
        bearer_req(
            "PUT",
            "/api/v1/aux-models/timeline-report",
            &key,
            Some(json!({"model": {"provider": "ollama", "model": "qwen"}})),
        ),
    )
    .await;
    assert_eq!(owned_resp.status(), StatusCode::OK);

    // GET keeps the five-task declaration order and route shape.
    let routes = route_body(&h, &key).await;
    assert_eq!(routes.len(), 5);
    assert_eq!(routes[0]["task"], "session-title");
    assert_eq!(routes[0]["reasoningEffort"], "high");
    assert_eq!(routes[1]["task"], "timeline-report");
    assert_eq!(
        routes[1]["model"],
        json!({"provider": "ollama", "model": "qwen"})
    );
    assert_eq!(routes[2]["task"], "translation");
    assert_eq!(routes[3]["task"], "auto-review");
    assert_eq!(routes[4]["task"], "compaction");

    // Negative paths: missing model, foreign model, bad effort, bad task, bad body.
    let missing = send(
        &h.app,
        bearer_req(
            "PUT",
            "/api/v1/aux-models/session-title",
            &key,
            Some(json!({"model": {"provider": "openai", "model": "no-such-model"}})),
        ),
    )
    .await;
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    let hidden = send(
        &h.app,
        bearer_req(
            "PUT",
            "/api/v1/aux-models/session-title",
            &key,
            Some(json!({"model": {"provider": "openai", "model": "hidden-model"}})),
        ),
    )
    .await;
    assert_eq!(hidden.status(), StatusCode::NOT_FOUND);
    let bad_effort = send(
        &h.app,
        bearer_req(
            "PUT",
            "/api/v1/aux-models/translation",
            &key,
            Some(json!({
                "model": {"provider": "openai", "model": "gpt-4.1"},
                "reasoningEffort": "extreme",
            })),
        ),
    )
    .await;
    assert_eq!(bad_effort.status(), StatusCode::BAD_REQUEST);
    let bad_task = send(
        &h.app,
        bearer_req(
            "PUT",
            "/api/v1/aux-models/bogus-task",
            &key,
            Some(json!({"model": "primary"})),
        ),
    )
    .await;
    assert_eq!(bad_task.status(), StatusCode::BAD_REQUEST);
    let bad_body = send(
        &h.app,
        bearer_req(
            "PUT",
            "/api/v1/aux-models/translation",
            &key,
            Some(json!({"reasoningEffort": 7})),
        ),
    )
    .await;
    assert_eq!(bad_body.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Rejected saves persist nothing: only the two accepted overrides remain.
    let stored = h.aux_models.list(owner).await.unwrap();
    assert_eq!(stored.len(), 2);
    assert_eq!(stored[0].task, "session-title");
    assert_eq!(stored[0].effort.as_deref(), Some("high"));
    assert_eq!(stored[1].task, "timeline-report");
    assert_eq!(stored[1].effort, None);
}

#[tokio::test]
async fn aux_model_http_effort_policy_and_clear_flow() {
    let h = harness();
    let owner = Uuid::now_v7();
    let key = api_key(&h, owner).await;

    // Symbolic primary route: canonical explicit effort accepted.
    let saved = send(
        &h.app,
        bearer_req(
            "PUT",
            "/api/v1/aux-models/auto-review",
            &key,
            Some(json!({"model": "primary", "reasoningEffort": "high"})),
        ),
    )
    .await;
    assert_eq!(saved.status(), StatusCode::OK);
    let route = body_json(saved).await;
    assert_eq!(route["model"], "primary");
    assert_eq!(route["reasoningEffort"], "high");

    // Symbolic primary route: unknown effort rejected, previous pref kept.
    let bad = send(
        &h.app,
        bearer_req(
            "PUT",
            "/api/v1/aux-models/auto-review",
            &key,
            Some(json!({"model": "primary", "reasoningEffort": "extreme"})),
        ),
    )
    .await;
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
    assert_eq!(route_body(&h, &key).await[3]["reasoningEffort"], "high");

    // Policies are accepted for every task without a catalog.
    for (task, effort) in [("translation", "lowest"), ("session-title", "inherit")] {
        let resp = send(
            &h.app,
            bearer_req(
                "PUT",
                &format!("/api/v1/aux-models/{task}"),
                &key,
                Some(json!({"model": "auxiliary", "reasoningEffort": effort})),
            ),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::OK, "{task}/{effort}");
    }

    // Clearing returns to the task's declared policy.
    let cleared = send(
        &h.app,
        bearer_req(
            "PUT",
            "/api/v1/aux-models/auto-review",
            &key,
            Some(json!({})),
        ),
    )
    .await;
    assert_eq!(cleared.status(), StatusCode::OK);
    let cleared = body_json(cleared).await;
    assert_eq!(cleared["model"], "primary");
    assert_eq!(cleared["reasoningEffort"], "inherit");
}

#[tokio::test]
async fn aux_model_http_routes_require_bearer_auth() {
    let h = harness();
    let get = Request::builder()
        .uri("/api/v1/aux-models")
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&h.app, get).await.status(), StatusCode::UNAUTHORIZED);

    let put = Request::builder()
        .method("PUT")
        .uri("/api/v1/aux-models/session-title")
        .header("content-type", "application/json")
        .body(Body::from("{}"))
        .unwrap();
    assert_eq!(send(&h.app, put).await.status(), StatusCode::UNAUTHORIZED);
}
