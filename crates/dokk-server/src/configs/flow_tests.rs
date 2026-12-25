//! Flow integration tests for the configs domain: admin-only writes and
//! section round-trips (mock stores, slice-local router via
//! `tower::ServiceExt::oneshot`). Public projection tests: `app_config_tests`.
use axum::body::Body;
use axum::http::header::CONTENT_TYPE;
use axum::http::{Request, StatusCode};
use axum::routing::post;
use axum::Router;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tower::ServiceExt;

use crate::app::{AppState, StoreSet};
use crate::auth::flow_tests::{bearer_req, body_json, send, signin, signup};
use crate::infra::{
    MockApiKeyStore, MockChatStore, MockConfigStore, MockCredentialStore, MockFolderStore,
    MockMessageStore, MockModelStore, MockPinStore, MockSessionStore, MockUserStore,
};
use crate::store::UserStore;

pub(crate) const TEST_SECRET: &str = "test-secret-key-for-jwt-encoding-at-least-256-bits-long!!";

pub(crate) struct ConfigHarness {
    pub app: Router,
    pub users: Arc<MockUserStore>,
    pub configs: Arc<MockConfigStore>,
    pub signup_enabled: Arc<AtomicBool>,
}

pub(crate) fn harness() -> ConfigHarness {
    let users = Arc::new(MockUserStore::default());
    let configs = Arc::new(MockConfigStore::default());
    let signup_enabled = Arc::new(AtomicBool::new(true));
    let state = AppState {
        stores: Arc::new(StoreSet {
            users: users.clone(),
            credentials: Arc::new(MockCredentialStore::default()),
            sessions: Arc::new(MockSessionStore::default()),
            api_keys: Arc::new(MockApiKeyStore::default()),
            chats: Arc::new(MockChatStore::default()),
            folders: Arc::new(MockFolderStore::default()),
            messages: Arc::new(MockMessageStore::default()),
            models: Arc::new(MockModelStore::default()),
            pins: Arc::new(MockPinStore::default()),
            configs: configs.clone(),
        }),
        jwt_secret: TEST_SECRET.into(),
        default_user_role: "pending".into(),
        signup_enabled: signup_enabled.clone(),
        openai_provider: None,
        ollama_provider: None,
    };
    let app = Router::new()
        .route("/api/v1/auths/signup", post(crate::auth::account::signup))
        .route("/api/v1/auths/signin", post(crate::auth::account::signin))
        .merge(crate::configs::routes::routes())
        .with_state(state);
    ConfigHarness {
        app,
        users,
        configs,
        signup_enabled,
    }
}

/// Sign up the first user (becomes admin) and return their bearer token.
pub(crate) async fn admin_token(h: &ConfigHarness, email: &str) -> String {
    signup(&h.app, email).await;
    let (_, body, _) = signin(&h.app, email, "testpass123").await;
    body["token"].as_str().unwrap().to_string()
}

/// Sign up a later user and assign `role`; returns their bearer token.
pub(crate) async fn user_token(h: &ConfigHarness, email: &str, role: &str) -> String {
    h.signup_enabled.store(true, Ordering::SeqCst);
    signup(&h.app, email).await;
    let user = h.users.get_user_by_email(email).await.unwrap().unwrap();
    h.users.update_user_role(user.id, role).await.unwrap();
    let (_, body, _) = signin(&h.app, email, "testpass123").await;
    body["token"].as_str().unwrap().to_string()
}

pub(crate) async fn get_anon(app: &Router, path: &str) -> axum::response::Response {
    app.clone()
        .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
        .await
        .unwrap()
}

pub(crate) async fn get_json(app: &Router, path: &str, token: &str) -> Value {
    let resp = send(app, bearer_req("GET", path, token, None)).await;
    assert_eq!(resp.status(), StatusCode::OK, "GET {path}");
    body_json(resp).await
}

pub(crate) async fn post_json(
    app: &Router,
    path: &str,
    token: &str,
    body: Value,
) -> (StatusCode, Value) {
    let resp = send(app, bearer_req("POST", path, token, Some(body))).await;
    let status = resp.status();
    (status, body_json(resp).await)
}

fn code_execution_body() -> Value {
    json!({
        "ENABLE_CODE_EXECUTION": true,
        "CODE_EXECUTION_ENGINE": "pyodide",
        "CODE_EXECUTION_JUPYTER_URL": null,
        "CODE_EXECUTION_JUPYTER_AUTH": null,
        "CODE_EXECUTION_JUPYTER_AUTH_TOKEN": null,
        "CODE_EXECUTION_JUPYTER_AUTH_PASSWORD": null,
        "CODE_EXECUTION_JUPYTER_TIMEOUT": null,
        "ENABLE_CODE_INTERPRETER": false,
        "CODE_INTERPRETER_ENGINE": "jupyter",
        "CODE_INTERPRETER_PROMPT_TEMPLATE": "tmpl",
        "CODE_INTERPRETER_JUPYTER_URL": "http://127.0.0.1:8888",
        "CODE_INTERPRETER_JUPYTER_AUTH": "token",
        "CODE_INTERPRETER_JUPYTER_AUTH_TOKEN": "not-a-secret",
        "CODE_INTERPRETER_JUPYTER_AUTH_PASSWORD": null,
        "CODE_INTERPRETER_JUPYTER_TIMEOUT": 60,
    })
}

#[tokio::test]
async fn config_export_import_and_namespace() {
    let h = harness();
    let token = admin_token(&h, "admin@test.local").await;

    assert_eq!(
        get_json(&h.app, "/api/v1/configs/export", &token).await,
        json!({})
    );

    let (status, body) = post_json(
        &h.app,
        "/api/v1/configs/import",
        &token,
        json!({"config": {"folders.enable": true, "ui.default_models": "qwen3.8-flash"}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["folders.enable"], true);
    assert_eq!(body["ui.default_models"], "qwen3.8-flash");

    assert_eq!(
        get_json(&h.app, "/api/v1/configs/namespace/folders", &token).await,
        json!({"folders.enable": true})
    );
    assert_eq!(
        get_json(&h.app, "/api/v1/configs/namespace/ui", &token).await,
        json!({"ui.default_models": "qwen3.8-flash"})
    );

    // Import overwrites existing keys; export reflects the latest value.
    let (status, body) = post_json(
        &h.app,
        "/api/v1/configs/import",
        &token,
        json!({"config": {"folders.enable": false}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["folders.enable"], false);
    assert_eq!(
        get_json(&h.app, "/api/v1/configs/export", &token).await,
        json!({"folders.enable": false, "ui.default_models": "qwen3.8-flash"})
    );
}

#[tokio::test]
async fn config_sections_roundtrip() {
    let h = harness();
    let token = admin_token(&h, "admin@test.local").await;

    assert_eq!(
        get_json(&h.app, "/api/v1/configs/connections", &token).await,
        json!({"ENABLE_BASE_MODELS_CACHE": false})
    );
    let (status, body) = post_json(
        &h.app,
        "/api/v1/configs/connections",
        &token,
        json!({"ENABLE_BASE_MODELS_CACHE": true}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"ENABLE_BASE_MODELS_CACHE": true}));
    assert_eq!(
        get_json(&h.app, "/api/v1/configs/connections", &token).await,
        json!({"ENABLE_BASE_MODELS_CACHE": true})
    );

    let visibility = json!({"visibility": {"sidebar": false, "chat": true}});
    let (status, body) = post_json(
        &h.app,
        "/api/v1/configs/interface/visibility",
        &token,
        visibility.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, visibility);
    assert_eq!(
        get_json(&h.app, "/api/v1/configs/namespace/ui", &token).await,
        json!({"ui.visibility": {"sidebar": false, "chat": true}})
    );

    let models = json!({
        "DEFAULT_MODELS": "m1",
        "DEFAULT_PINNED_MODELS": "m2",
        "MODEL_ORDER_LIST": ["m1", "m2"],
        "DEFAULT_MODEL_METADATA": {"m1": {"description": "one"}},
        "DEFAULT_MODEL_PARAMS": {"function_calling": true},
    });
    let (status, body) = post_json(&h.app, "/api/v1/configs/models", &token, models.clone()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, models);
    assert_eq!(
        get_json(&h.app, "/api/v1/configs/models", &token).await,
        models
    );
    assert_eq!(
        get_json(&h.app, "/api/v1/configs/models/defaults", &token).await,
        json!({
            "DEFAULT_MODEL_METADATA": {"m1": {"description": "one"}},
            "DEFAULT_FUNCTION_CALLING": true,
        })
    );
}

#[tokio::test]
async fn config_subagents_suggestions_banners_roundtrip() {
    let h = harness();
    let token = admin_token(&h, "admin@test.local").await;

    let subagents = json!({
        "ENABLE_SUBAGENTS": true,
        "SUBAGENTS_MAX_CONCURRENT": 2,
        "SUBAGENTS_MAX_ASYNC": null,
        "SUBAGENTS_MAX_ITERATIONS": null,
        "SUBAGENTS_MAX_OUTPUT": null,
        "SUBAGENTS_SYSTEM_PROMPT": "be brief",
        "SUBAGENTS_MODEL_IDS": ["m1"],
    });
    let (status, body) = post_json(
        &h.app,
        "/api/v1/configs/subagents",
        &token,
        json!({
            "ENABLE_SUBAGENTS": true,
            "SUBAGENTS_MAX_CONCURRENT": 2,
            "SUBAGENTS_SYSTEM_PROMPT": "be brief",
            "SUBAGENTS_MODEL_IDS": ["m1"],
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, subagents);
    assert_eq!(
        get_json(&h.app, "/api/v1/configs/subagents", &token).await,
        subagents
    );

    let (status, body) = post_json(
        &h.app,
        "/api/v1/configs/suggestions",
        &token,
        json!({
            "suggestions": [{"title": ["Hi"], "content": "Hello"}],
            "i18n": {"de": {"Hi": "Hallo"}},
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({
            "suggestions": [{"title": ["Hi"], "content": "Hello"}],
            "i18n": {"de": {"Hi": "Hallo"}},
        })
    );

    assert_eq!(
        get_json(&h.app, "/api/v1/configs/banners", &token).await,
        json!([])
    );
    let banner = json!({
        "i18n": null,
        "id": "b1",
        "type": "info",
        "title": null,
        "content": "Welcome",
        "dismissible": true,
        "timestamp": 1_700_000_000i64,
    });
    let (status, body) = post_json(
        &h.app,
        "/api/v1/configs/banners",
        &token,
        json!({"banners": [banner.clone()]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!([banner]));
    assert_eq!(
        get_json(&h.app, "/api/v1/configs/banners", &token).await,
        json!([banner])
    );
}

#[tokio::test]
async fn config_code_execution_roundtrip() {
    let h = harness();
    let token = admin_token(&h, "admin@test.local").await;

    let defaults = get_json(&h.app, "/api/v1/configs/code_execution", &token).await;
    assert_eq!(defaults["ENABLE_CODE_EXECUTION"], true);
    assert_eq!(defaults["CODE_EXECUTION_ENGINE"], "pyodide");
    assert_eq!(defaults["CODE_EXECUTION_JUPYTER_TIMEOUT"], Value::Null);

    let form = code_execution_body();
    let (status, body) = post_json(
        &h.app,
        "/api/v1/configs/code_execution",
        &token,
        form.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, form);
    assert_eq!(
        get_json(&h.app, "/api/v1/configs/code_execution", &token).await,
        form
    );
}

#[tokio::test]
async fn config_subagents_limit_validation() {
    let h = harness();
    let token = admin_token(&h, "admin@test.local").await;

    let (status, body) = post_json(
        &h.app,
        "/api/v1/configs/subagents",
        &token,
        json!({
            "ENABLE_SUBAGENTS": true,
            "SUBAGENTS_MAX_CONCURRENT": 0,
            "SUBAGENTS_MAX_ASYNC": -1,
            "SUBAGENTS_MAX_ITERATIONS": 3,
            "SUBAGENTS_SYSTEM_PROMPT": "p",
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["SUBAGENTS_MAX_CONCURRENT"], Value::Null);
    assert_eq!(body["SUBAGENTS_MAX_ASYNC"], Value::Null);
    assert_eq!(body["SUBAGENTS_MAX_ITERATIONS"], 3);
    assert_eq!(body["SUBAGENTS_MODEL_IDS"], json!([]));

    for bad in [
        json!({"ENABLE_SUBAGENTS": true, "SUBAGENTS_MAX_ITERATIONS": -1, "SUBAGENTS_SYSTEM_PROMPT": "p"}),
        json!({"ENABLE_SUBAGENTS": true, "SUBAGENTS_MAX_CONCURRENT": -2, "SUBAGENTS_SYSTEM_PROMPT": "p"}),
    ] {
        let (status, _) = post_json(&h.app, "/api/v1/configs/subagents", &token, bad).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
}

#[tokio::test]
async fn config_models_validation() {
    let h = harness();
    let token = admin_token(&h, "admin@test.local").await;
    let (status, _) = post_json(
        &h.app,
        "/api/v1/configs/models",
        &token,
        json!({"DEFAULT_MODEL_PARAMS": "oops"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = post_json(
        &h.app,
        "/api/v1/configs/models",
        &token,
        json!({"DEFAULT_MODEL_METADATA": [1, 2]}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn config_writes_are_admin_only() {
    let h = harness();
    let admin = admin_token(&h, "admin@test.local").await;
    let user = user_token(&h, "user@test.local", "user").await;
    let pending = user_token(&h, "pending@test.local", "pending").await;

    assert_eq!(
        get_anon(&h.app, "/api/v1/configs/export").await.status(),
        StatusCode::UNAUTHORIZED
    );
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/configs/import")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"config":{}}"#))
        .unwrap();
    assert_eq!(send(&h.app, req).await.status(), StatusCode::UNAUTHORIZED);

    let admin_writes: Vec<(&str, Value)> = vec![
        (
            "/api/v1/configs/import",
            json!({"config": {"folders.enable": true}}),
        ),
        (
            "/api/v1/configs/interface/visibility",
            json!({"visibility": {"chat": true}}),
        ),
        (
            "/api/v1/configs/connections",
            json!({"ENABLE_BASE_MODELS_CACHE": true}),
        ),
        ("/api/v1/configs/models", json!({})),
        (
            "/api/v1/configs/subagents",
            json!({"ENABLE_SUBAGENTS": false, "SUBAGENTS_SYSTEM_PROMPT": ""}),
        ),
        ("/api/v1/configs/suggestions", json!({})),
        ("/api/v1/configs/banners", json!({"banners": []})),
        ("/api/v1/configs/code_execution", code_execution_body()),
    ];
    let admin_reads = [
        "/api/v1/configs/export",
        "/api/v1/configs/namespace/ui",
        "/api/v1/configs/connections",
        "/api/v1/configs/models",
        "/api/v1/configs/subagents",
        "/api/v1/configs/code_execution",
    ];
    for token in [&user, &pending] {
        for (path, body) in &admin_writes {
            let (status, _) = post_json(&h.app, path, token, body.clone()).await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "POST {path} must be admin-only"
            );
        }
        for path in admin_reads {
            let resp = send(&h.app, bearer_req("GET", path, token, None)).await;
            assert_eq!(
                resp.status(),
                StatusCode::FORBIDDEN,
                "GET {path} must be admin-only"
            );
        }
    }

    // Verified-user read routes: role user OK, pending forbidden.
    for path in ["/api/v1/configs/models/defaults", "/api/v1/configs/banners"] {
        assert_eq!(
            send(&h.app, bearer_req("GET", path, &user, None))
                .await
                .status(),
            StatusCode::OK,
            "GET {path} as user"
        );
        assert_eq!(
            send(&h.app, bearer_req("GET", path, &pending, None))
                .await
                .status(),
            StatusCode::FORBIDDEN,
            "GET {path} as pending"
        );
        assert_eq!(
            get_anon(&h.app, path).await.status(),
            StatusCode::UNAUTHORIZED,
            "GET {path} anonymous"
        );
    }

    // Admin keeps access to the same routes after all negatives.
    let (status, _) = post_json(
        &h.app,
        "/api/v1/configs/import",
        &admin,
        json!({"config": {"folders.enable": false}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}
