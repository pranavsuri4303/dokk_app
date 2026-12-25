//! Handler contract tests: `oneshot` requests against the configs slice
//! router asserting status + response field sets match `docs/api/domains/configs.json`.
use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

use crate::auth::flow_tests::{bearer_req, body_json, send};
use crate::configs::flow_tests::{admin_token, get_anon, harness};

async fn get_json(app: &axum::Router, path: &str, token: &str) -> Value {
    let resp = send(app, bearer_req("GET", path, token, None)).await;
    assert_eq!(resp.status(), StatusCode::OK, "GET {path}");
    body_json(resp).await
}

fn keys(value: &Value) -> Vec<String> {
    let mut k: Vec<String> = value
        .as_object()
        .expect("response must be an object")
        .keys()
        .cloned()
        .collect();
    k.sort();
    k
}

fn strs(items: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = items.iter().map(|s| (*s).to_string()).collect();
    v.sort();
    v
}

#[tokio::test]
async fn config_forms_match_slice_fields() {
    let h = harness();
    let token = admin_token(&h, "admin@test.local").await;

    assert_eq!(
        keys(&get_json(&h.app, "/api/v1/configs/connections", &token).await),
        strs(&["ENABLE_BASE_MODELS_CACHE"])
    );
    assert_eq!(
        keys(&get_json(&h.app, "/api/v1/configs/models", &token).await),
        strs(&[
            "DEFAULT_MODELS",
            "DEFAULT_PINNED_MODELS",
            "MODEL_ORDER_LIST",
            "DEFAULT_MODEL_METADATA",
            "DEFAULT_MODEL_PARAMS"
        ])
    );
    assert_eq!(
        keys(&get_json(&h.app, "/api/v1/configs/models/defaults", &token).await),
        strs(&["DEFAULT_MODEL_METADATA", "DEFAULT_FUNCTION_CALLING"])
    );
    assert_eq!(
        keys(&get_json(&h.app, "/api/v1/configs/subagents", &token).await),
        strs(&[
            "ENABLE_SUBAGENTS",
            "SUBAGENTS_MAX_CONCURRENT",
            "SUBAGENTS_MAX_ASYNC",
            "SUBAGENTS_MAX_ITERATIONS",
            "SUBAGENTS_MAX_OUTPUT",
            "SUBAGENTS_SYSTEM_PROMPT",
            "SUBAGENTS_MODEL_IDS"
        ])
    );
    assert_eq!(
        keys(&get_json(&h.app, "/api/v1/configs/code_execution", &token).await),
        strs(&[
            "ENABLE_CODE_EXECUTION",
            "CODE_EXECUTION_ENGINE",
            "CODE_EXECUTION_JUPYTER_URL",
            "CODE_EXECUTION_JUPYTER_AUTH",
            "CODE_EXECUTION_JUPYTER_AUTH_TOKEN",
            "CODE_EXECUTION_JUPYTER_AUTH_PASSWORD",
            "CODE_EXECUTION_JUPYTER_TIMEOUT",
            "ENABLE_CODE_INTERPRETER",
            "CODE_INTERPRETER_ENGINE",
            "CODE_INTERPRETER_PROMPT_TEMPLATE",
            "CODE_INTERPRETER_JUPYTER_URL",
            "CODE_INTERPRETER_JUPYTER_AUTH",
            "CODE_INTERPRETER_JUPYTER_AUTH_TOKEN",
            "CODE_INTERPRETER_JUPYTER_AUTH_PASSWORD",
            "CODE_INTERPRETER_JUPYTER_TIMEOUT"
        ])
    );

    // KV endpoints: objects keyed by dotted config key.
    assert_eq!(
        get_json(&h.app, "/api/v1/configs/export", &token).await,
        json!({"ui.enable_signup": false})
    );
    assert_eq!(
        get_json(&h.app, "/api/v1/configs/namespace/ui", &token).await,
        json!({"ui.enable_signup": false})
    );

    // interface/visibility echoes the form.
    let resp = send(
        &h.app,
        bearer_req(
            "POST",
            "/api/v1/configs/interface/visibility",
            &token,
            Some(json!({"visibility": {"chat": true}})),
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(keys(&body_json(resp).await), strs(&["visibility"]));

    // banners: list of BannerModel (empty by default).
    assert_eq!(
        get_json(&h.app, "/api/v1/configs/banners", &token).await,
        json!([])
    );
}

#[tokio::test]
async fn public_config_shape_matches_slice() {
    let h = harness();
    let resp = get_anon(&h.app, "/api/config").await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;

    assert_eq!(
        keys(&body),
        strs(&[
            "onboarding",
            "status",
            "name",
            "version",
            "default_locale",
            "i18n",
            "oauth",
            "features"
        ])
    );
    assert_eq!(keys(&body["oauth"]), strs(&["providers", "auto_redirect"]));
    assert_eq!(
        keys(&body["features"]),
        strs(&[
            "slim",
            "auth_sessions",
            "browser_session_idle_timeout",
            "tether",
            "auth",
            "auth_trusted_header",
            "enable_signup_password_confirmation",
            "enable_ldap",
            "enable_signup",
            "enable_login_form",
            "enable_websocket"
        ])
    );
}

#[tokio::test]
async fn config_routes_enforce_methods_auth_and_stubs() {
    let h = harness();
    let token = admin_token(&h, "admin@test.local").await;

    // Wrong verb -> 405.
    let resp = send(
        &h.app,
        bearer_req("GET", "/api/v1/configs/import", &token, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::METHOD_NOT_ALLOWED);

    // Unauthenticated admin route -> 401.
    let req = Request::builder()
        .uri("/api/v1/configs/export")
        .body(Body::empty())
        .unwrap();
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // Deferred vendor routes answer 501 with a NotImplemented marker (R6).
    for path in [
        "/api/v1/configs/connectors",
        "/api/v1/configs/tool_servers",
        "/api/v1/configs/machines",
        "/api/v1/configs/connections/catalog",
        "/api/v1/configs/connectors/catalog",
        "/api/v1/configs/router_models",
    ] {
        let resp = send(&h.app, bearer_req("GET", path, &token, None)).await;
        assert_eq!(resp.status(), StatusCode::NOT_IMPLEMENTED, "GET {path}");
        let body = body_json(resp).await;
        assert!(
            body["error"].as_str().unwrap().contains("NotImplemented"),
            "{body}"
        );
    }
    // Stubs still require authentication.
    let resp = send(
        &h.app,
        bearer_req(
            "POST",
            "/api/v1/configs/oauth/clients/register",
            &token,
            Some(json!({})),
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::NOT_IMPLEMENTED);
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/configs/machines/verify")
        .body(Body::empty())
        .unwrap();
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}
