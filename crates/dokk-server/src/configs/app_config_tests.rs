//! Flow integration tests for the public `GET /api/config` projection:
//! anonymous/verified/pending shapes, secret allowlist, invalid token, and
//! persisted signup-gate precedence (mock stores, slice-local router).
use axum::http::StatusCode;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;

use crate::auth::flow_tests::{bearer_req, body_json, send};
use crate::configs::flow_tests::{admin_token, get_anon, get_json, harness, post_json, user_token};
use crate::store::ConfigStore;

#[tokio::test]
async fn config_public_projection_anonymous_and_onboarding() {
    let h = harness();

    let resp = get_anon(&h.app, "/api/config").await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(body["onboarding"], true);
    assert_eq!(body["status"], true);
    assert_eq!(body["name"], "Dokk");
    assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(body["default_locale"], "");
    assert_eq!(body["i18n"], json!({}));
    assert_eq!(
        body["oauth"],
        json!({"providers": {}, "auto_redirect": null})
    );
    assert_eq!(
        body["features"],
        json!({
            "slim": false,
            "auth_sessions": true,
            "browser_session_idle_timeout": -1,
            "tether": false,
            "auth": true,
            "auth_trusted_header": false,
            "enable_signup_password_confirmation": false,
            "enable_ldap": false,
            "enable_signup": true,
            "enable_login_form": true,
            "enable_websocket": true,
        })
    );
    assert!(body.get("default_models").is_none());
    assert!(body.get("user_count").is_none());
    assert!(body.get("ui").is_none());

    // First admin signup creates a user and flips the in-process signup gate.
    let _admin = admin_token(&h, "admin@test.local").await;
    let resp = get_anon(&h.app, "/api/config").await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert!(body.get("onboarding").is_none());
    assert_eq!(body["features"]["enable_signup"], false);
}

#[tokio::test]
async fn config_public_projection_authenticated() {
    let h = harness();
    let admin = admin_token(&h, "admin@test.local").await;

    let (status, _) = post_json(
        &h.app,
        "/api/v1/configs/import",
        &admin,
        json!({"config": {
            "folders.enable": false,
            "ui.default_models": "m1",
            "ui.prompt_suggestions": [{"title": ["a"], "content": "b"}],
            "ui.prompt_suggestions_i18n": {"de": {"a": "A"}},
            "ui.pending_user_overlay_title": "Pending",
            "ui.pending_user_overlay_content": "Wait for approval",
            "ui.visibility": {"chat": true},
            "ui.i18n": {"en-US": {"hello": "hi"}},
            "user.permissions": {"chat": {"delete": false}},
            "subagents.enable": true,
            "oauth.auto_redirect": true,
        }}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let resp = send(&h.app, bearer_req("GET", "/api/config", &admin, None)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(body["default_models"], "m1");
    assert_eq!(body["fallback_default_models"], "m1");
    assert_eq!(
        body["default_prompt_suggestions"],
        json!([{"title": ["a"], "content": "b"}])
    );
    assert_eq!(
        body["default_prompt_suggestions_i18n"],
        json!({"de": {"a": "A"}})
    );
    assert_eq!(body["user_count"], 1);
    assert_eq!(body["i18n"], json!({"en-US": {"hello": "hi"}}));
    assert_eq!(
        body["oauth"],
        json!({"providers": {}, "auto_redirect": true})
    );
    assert_eq!(
        body["code"],
        json!({"engine": "pyodide", "interpreter_engine": "pyodide"})
    );
    assert_eq!(body["file"]["full_context"], false);
    assert_eq!(
        body["file"]["image_compression"],
        json!({"width": null, "height": null})
    );
    assert_eq!(body["permissions"], json!({"chat": {"delete": false}}));
    assert_eq!(body["ui"]["pending_user_overlay_title"], "Pending");
    assert_eq!(body["ui"]["visibility"], json!({"chat": true}));
    assert_eq!(body["ui"]["response_watermark"], Value::Null);
    assert_eq!(body["features"]["enable_folders"], false);
    assert_eq!(body["features"]["enable_subagents"], true);
    assert_eq!(body["features"]["enable_api_keys"], false);
    assert_eq!(body["features"]["enable_password_change_form"], true);
    assert_eq!(body["features"]["folder_max_file_count"], Value::Null);

    // Pending users get the overlay block only.
    let pending = user_token(&h, "pending@test.local", "pending").await;
    let resp = send(&h.app, bearer_req("GET", "/api/config", &pending, None)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert!(body.get("default_models").is_none());
    assert!(body.get("user_count").is_none());
    assert_eq!(
        body["ui"],
        json!({
            "pending_user_overlay_title": "Pending",
            "pending_user_overlay_content": "Wait for approval",
        })
    );
    assert!(body["features"].get("enable_folders").is_none());
}

#[tokio::test]
async fn config_public_projection_never_exposes_secret_keys() {
    let h = harness();
    let admin = admin_token(&h, "admin@test.local").await;
    let sentinel = "sentinel-value-not-a-secret";

    let (status, _) = post_json(
        &h.app,
        "/api/v1/configs/import",
        &admin,
        json!({"config": {
            "openai.api_configs": {"0": {"key": sentinel}},
            "oauth.google.client_secret": sentinel,
            "oauth.enable": true,
            "tool_server.connections": [{"key": sentinel}],
            "machines.connections": [{"key": sentinel}],
            "webui.url": "http://localhost:8080",
            "folders.enable": true,
        }}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    for token in [None, Some(admin.as_str())] {
        let resp = match token {
            Some(t) => send(&h.app, bearer_req("GET", "/api/config", t, None)).await,
            None => get_anon(&h.app, "/api/config").await,
        };
        assert_eq!(resp.status(), StatusCode::OK);
        let text = body_json(resp).await.to_string();
        assert!(!text.contains(sentinel), "secret value leaked: {text}");
        for key in [
            "openai.api_configs",
            "client_secret",
            "tool_server.connections",
            "machines.connections",
            "webui.url",
        ] {
            assert!(!text.contains(key), "secret key leaked: {key}");
        }
    }

    // Admin export stays raw config-table parity (admin-only).
    let export = get_json(&h.app, "/api/v1/configs/export", &admin).await;
    assert_eq!(export["folders.enable"], true);
}

#[tokio::test]
async fn config_public_rejects_invalid_token() {
    let h = harness();
    let resp = send(
        &h.app,
        bearer_req("GET", "/api/config", "not-a-valid-token", None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        get_anon(&h.app, "/api/config").await.status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn config_signup_gate_reads_persisted_flag_first() {
    let h = harness();
    // Atomic starts true; a persisted false wins.
    h.configs.set_signup_enabled(false).await.unwrap();
    let body = body_json(get_anon(&h.app, "/api/config").await).await;
    assert_eq!(body["features"]["enable_signup"], false);

    // Persisted true overrides a false atomic (post-restart wiring shape).
    h.signup_enabled.store(false, Ordering::SeqCst);
    h.configs.set_signup_enabled(true).await.unwrap();
    let body = body_json(get_anon(&h.app, "/api/config").await).await;
    assert_eq!(body["features"]["enable_signup"], true);
}
