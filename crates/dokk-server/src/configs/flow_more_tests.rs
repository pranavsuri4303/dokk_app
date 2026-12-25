#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
//! Overflow tests from `flow_tests.rs` (file-length ratchet).

use axum::body::Body;
use axum::http::header::CONTENT_TYPE;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};

use crate::auth::flow_tests::{bearer_req, send};
use crate::configs::flow_tests::{
    admin_token, code_execution_body, get_anon, harness, post_json, user_token,
};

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
