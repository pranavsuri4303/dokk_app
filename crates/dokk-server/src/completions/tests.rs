//! Handler contract tests for `POST /api/chat/completions`.
//! Tests the route against `build_router` with a mock provider via
//! `tower::ServiceExt::oneshot`.

#![allow(clippy::doc_markdown)]

mod realtime_flow;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use chrono::Utc;
use futures::stream::BoxStream;
use futures::StreamExt;
use serde_json::json;
use std::sync::Arc;
use tower::ServiceExt;
use uuid::Uuid;

use crate::app::{build_router, AppState, StoreSet};
use crate::auth::flow_tests::{bearer_req, body_json, signin, signup, TEST_SECRET};
use crate::completions::providers::{
    Delta, Provider, ProviderError, ProviderModel, ProviderRequest,
};
use crate::infra::{
    MockAccessGrantStore, MockApiKeyStore, MockChatStore, MockConfigStore, MockConnectionStore,
    MockCredentialStore, MockFileStore, MockFolderStore, MockGroupStore, MockMessageStore,
    MockModelStore, MockPinStore, MockPromptStore, MockRealtimeHandle, MockSessionStore,
    MockToolServerStore, MockUserStore,
};
use crate::store::ModelRecord;

struct MockCompletionProvider {
    deltas: Vec<Delta>,
}

#[async_trait::async_trait]
impl Provider for MockCompletionProvider {
    fn id(&self) -> &'static str {
        "mock"
    }

    async fn list_models(&self) -> Result<Vec<ProviderModel>, ProviderError> {
        Ok(vec![])
    }

    async fn stream(
        &self,
        _req: ProviderRequest,
    ) -> Result<BoxStream<'static, Result<Delta, ProviderError>>, ProviderError> {
        let deltas: Vec<Result<Delta, ProviderError>> =
            self.deltas.clone().into_iter().map(Ok).collect();
        Ok(futures::stream::iter(deltas).boxed())
    }
}

struct TestApp {
    app: Router,
    models: Arc<MockModelStore>,
    realtime: Arc<MockRealtimeHandle>,
    signup_enabled: Arc<std::sync::atomic::AtomicBool>,
}

fn test_app_with_provider(deltas: Vec<Delta>) -> TestApp {
    test_app_with(Arc::new(MockCompletionProvider { deltas }))
}

fn test_app_with(provider: Arc<dyn Provider>) -> TestApp {
    let users = Arc::new(MockUserStore::default());
    let credentials = Arc::new(MockCredentialStore::default());
    let sessions = Arc::new(MockSessionStore::default());
    let api_keys = Arc::new(MockApiKeyStore::default());
    let chats = Arc::new(MockChatStore::default());
    let messages = Arc::new(MockMessageStore::default());
    let models = Arc::new(MockModelStore::default());
    let realtime = Arc::new(MockRealtimeHandle::default());
    let signup_enabled = Arc::new(std::sync::atomic::AtomicBool::new(true));

    let state = AppState {
        stores: Arc::new(StoreSet {
            users,
            credentials,
            sessions,
            api_keys,
            chats,
            folders: Arc::new(MockFolderStore::default()),
            messages,
            models: models.clone(),
            pins: Arc::new(MockPinStore::default()),
            prompts: Arc::new(MockPromptStore::default()),
            tools: Arc::new(MockToolServerStore::default()),
            files: Arc::new(MockFileStore::default()),
            connections: Arc::new(MockConnectionStore::default()),
            configs: Arc::new(MockConfigStore::default()),
            groups: Arc::new(MockGroupStore::default()),
            access_grants: Arc::new(MockAccessGrantStore::default()),
            knowledge: Arc::new(crate::infra::MockKnowledgeStore::new(Arc::new(
                crate::infra::MockAccessGrantStore::default(),
            ))),
            knowledge_chunks: Arc::new(crate::infra::MockKnowledgeChunkStore::default()),
            realtime: realtime.clone(),
            session_events: Arc::new(crate::infra::MockEventLogStore::default()),
            approvals: Arc::new(crate::infra::MockApprovalStore::default()),
            mcp: Arc::new(crate::infra::MockMcpServerStore::default()),
            workspaces: Arc::new(crate::infra::MockWorkspaceStore::default()),
            search: Arc::new(crate::infra::MockSessionSearchStore::default()),
            compactions: Arc::new(crate::infra::MockCompactionStore::default()),
            aux_models: Arc::new(crate::infra::MockAuxModelStore::default()),
        }),
        jwt_secret: TEST_SECRET.into(),
        default_user_role: "pending".into(),
        signup_enabled: signup_enabled.clone(),
        openai_provider: Some(provider),
        ollama_provider: None,
    };
    TestApp {
        app: build_router(state),
        models,
        realtime,
        signup_enabled,
    }
}

async fn auth_token(app: &Router) -> String {
    signup(app, "comp-tester@test.local").await;
    let (_, body, _) = signin(app, "comp-tester@test.local", "testpass123").await;
    body["token"].as_str().unwrap().to_string()
}

async fn seed_model(models: &MockModelStore) {
    models
        .insert(ModelRecord {
            id: "test-model".into(),
            user_id: Some(Uuid::now_v7()),
            base_model_id: Some("gpt-4".into()),
            name: "Test Model".into(),
            meta: None,
            params: None,
            is_active: true,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
        .await;
}

#[tokio::test]
async fn completion_requires_auth() {
    let t = test_app_with_provider(vec![]);
    seed_model(&t.models).await;
    let req = Request::builder()
        .method("POST")
        .uri("/api/chat/completions")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({"model":"test-model","messages":[{"role":"user","content":"hi"}],"id":"req-1","stream":true}).to_string(),
        ))
        .unwrap();
    let resp = t.app.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn new_chat_completion_streams_sse() {
    let t = test_app_with_provider(vec![
        Delta::content("Hello"),
        Delta::content(" world"),
        Delta::finish("stop"),
    ]);
    seed_model(&t.models).await;
    let token = auth_token(&t.app).await;

    let req = bearer_req(
        "POST",
        "/api/chat/completions",
        &token,
        Some(json!({
            "model": "test-model",
            "messages": [{"role": "user", "content": "hi"}],
            "id": Uuid::now_v7().to_string(),
            "parent_id": null,
            "stream": true,
        })),
    );
    let resp = t.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok()),
        Some("text/event-stream")
    );
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let body_str = String::from_utf8_lossy(&bytes);
    assert!(body_str.contains("data: "));
    assert!(body_str.contains("Hello"));
    assert!(body_str.contains("world"));
    assert!(body_str.contains("data: [DONE]"));
}

#[tokio::test]
async fn existing_chat_completion() {
    let t = test_app_with_provider(vec![Delta::content("reply"), Delta::finish("stop")]);
    seed_model(&t.models).await;
    let token = auth_token(&t.app).await;

    let req = bearer_req(
        "POST",
        "/api/v1/chats/new",
        &token,
        Some(json!({"chat": {"title": "Existing"}})),
    );
    let resp = t.app.clone().oneshot(req).await.unwrap();
    let chat_id = body_json(resp).await["id"].as_str().unwrap().to_string();

    let req = bearer_req(
        "POST",
        "/api/chat/completions",
        &token,
        Some(json!({
            "model": "test-model",
            "messages": [{"role": "user", "content": "hello"}],
            "id": Uuid::now_v7().to_string(),
            "chat_id": chat_id,
            "stream": true,
        })),
    );
    let resp = t.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let body_str = String::from_utf8_lossy(&bytes);
    assert!(body_str.contains("reply"));
    assert!(body_str.contains("data: [DONE]"));
}

#[tokio::test]
async fn model_not_found_returns_404() {
    let t = test_app_with_provider(vec![]);
    let token = auth_token(&t.app).await;

    let req = bearer_req(
        "POST",
        "/api/chat/completions",
        &token,
        Some(json!({
            "model": "no-such-model",
            "messages": [{"role":"user","content":"test"}],
            "id": Uuid::now_v7().to_string(),
            "stream": true,
        })),
    );
    let resp = t.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn invalid_chat_id_returns_400() {
    let t = test_app_with_provider(vec![]);
    seed_model(&t.models).await;
    let token = auth_token(&t.app).await;

    let req = bearer_req(
        "POST",
        "/api/chat/completions",
        &token,
        Some(json!({
            "model": "test-model",
            "messages": [{"role":"user","content":"test"}],
            "id": Uuid::now_v7().to_string(),
            "chat_id": "not-a-uuid",
            "stream": true,
        })),
    );
    let resp = t.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn cross_user_chat_rejected() {
    let t = test_app_with_provider(vec![]);
    seed_model(&t.models).await;
    let token_a = {
        signup(&t.app, "user-a-comp@test.local").await;
        let (_, body, _) = signin(&t.app, "user-a-comp@test.local", "testpass123").await;
        body["token"].as_str().unwrap().to_string()
    };
    // Re-enable signup for user B.
    t.signup_enabled
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let token_b = {
        signup(&t.app, "user-b-comp@test.local").await;
        let (_, body, _) = signin(&t.app, "user-b-comp@test.local", "testpass123").await;
        body["token"].as_str().unwrap().to_string()
    };

    let req = bearer_req(
        "POST",
        "/api/v1/chats/new",
        &token_a,
        Some(json!({"chat": {"title": "A's Chat"}})),
    );
    let resp = t.app.clone().oneshot(req).await.unwrap();
    let chat_id = body_json(resp).await["id"].as_str().unwrap().to_string();

    let req = bearer_req(
        "POST",
        "/api/chat/completions",
        &token_b,
        Some(json!({
            "model": "test-model",
            "messages": [{"role":"user","content":"test"}],
            "id": Uuid::now_v7().to_string(),
            "chat_id": chat_id,
            "stream": true,
        })),
    );
    let resp = t.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn stream_false_returns_json() {
    let t = test_app_with_provider(vec![Delta::content("full reply"), Delta::finish("stop")]);
    seed_model(&t.models).await;
    let token = auth_token(&t.app).await;

    let req = bearer_req(
        "POST",
        "/api/chat/completions",
        &token,
        Some(json!({
            "model": "test-model",
            "messages": [{"role":"user","content":"hello"}],
            "id": Uuid::now_v7().to_string(),
            "parent_id": null,
            "stream": false,
        })),
    );
    let resp = t.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(body["object"], "chat.completion");
    assert!(body["choices"][0]["message"]["content"]
        .as_str()
        .unwrap()
        .contains("full reply"));
}

#[tokio::test]
async fn provider_error_maps_to_downstream() {
    struct ErrorProvider;
    #[async_trait::async_trait]
    impl Provider for ErrorProvider {
        fn id(&self) -> &'static str {
            "error"
        }
        async fn list_models(&self) -> Result<Vec<ProviderModel>, ProviderError> {
            Ok(vec![])
        }
        async fn stream(
            &self,
            _req: ProviderRequest,
        ) -> Result<BoxStream<'static, Result<Delta, ProviderError>>, ProviderError> {
            Err(ProviderError::Http {
                status: 503,
                body: "upstream down".into(),
            })
        }
    }

    let models = Arc::new(MockModelStore::default());
    models
        .insert(ModelRecord {
            id: "test-model".into(),
            user_id: Some(Uuid::now_v7()),
            base_model_id: Some("gpt-4".into()),
            name: "Test".into(),
            meta: None,
            params: None,
            is_active: true,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
        .await;
    let state = AppState {
        stores: Arc::new(StoreSet {
            users: Arc::new(MockUserStore::default()),
            credentials: Arc::new(MockCredentialStore::default()),
            sessions: Arc::new(MockSessionStore::default()),
            api_keys: Arc::new(MockApiKeyStore::default()),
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
            access_grants: Arc::new(MockAccessGrantStore::default()),
            knowledge: Arc::new(crate::infra::MockKnowledgeStore::new(Arc::new(
                crate::infra::MockAccessGrantStore::default(),
            ))),
            knowledge_chunks: Arc::new(crate::infra::MockKnowledgeChunkStore::default()),
            realtime: Arc::new(MockRealtimeHandle::default()),
            session_events: Arc::new(crate::infra::MockEventLogStore::default()),
            approvals: Arc::new(crate::infra::MockApprovalStore::default()),
            mcp: Arc::new(crate::infra::MockMcpServerStore::default()),
            workspaces: Arc::new(crate::infra::MockWorkspaceStore::default()),
            search: Arc::new(crate::infra::MockSessionSearchStore::default()),
            compactions: Arc::new(crate::infra::MockCompactionStore::default()),
            aux_models: Arc::new(crate::infra::MockAuxModelStore::default()),
        }),
        jwt_secret: TEST_SECRET.into(),
        default_user_role: "pending".into(),
        signup_enabled: Arc::new(std::sync::atomic::AtomicBool::new(true)),
        openai_provider: Some(Arc::new(ErrorProvider) as Arc<dyn Provider>),
        ollama_provider: None,
    };
    let app = build_router(state);
    let token = auth_token(&app).await;

    let req = bearer_req(
        "POST",
        "/api/chat/completions",
        &token,
        Some(json!({
            "model": "test-model",
            "messages": [{"role":"user","content":"hi"}],
            "id": Uuid::now_v7().to_string(),
            "parent_id": null,
            "stream": true,
        })),
    );
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_GATEWAY);
}
