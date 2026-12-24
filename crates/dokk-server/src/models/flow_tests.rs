//! Flow integration tests for model endpoints against `build_router` with mock stores.
#![allow(clippy::doc_markdown)]
use axum::http::StatusCode;
use serde_json::json;
use tower::ServiceExt;

use crate::auth::flow_tests::{bearer_req, body_json, harness, signin, signup};

async fn auth_token(app: &axum::Router) -> String {
    signup(app, "model-tester@test.local").await;
    let (_, body, _) = signin(app, "model-tester@test.local", "testpass123").await;
    body["token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn list_models_returns_envelope() {
    let h = harness();
    let token = auth_token(&h.app).await;
    let req = bearer_req("GET", "/api/v1/models", &token, None);
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert!(body["data"].is_array());
}

#[tokio::test]
async fn create_and_get_model() {
    let h = harness();
    let token = auth_token(&h.app).await;
    let model_id = format!("test-model-{}", uuid::Uuid::now_v7());
    let req = bearer_req(
        "POST",
        "/api/v1/models/create",
        &token,
        Some(json!({
            "id": model_id,
            "name": "Test Model",
            "base_model_id": "gpt-4",
            "is_active": true
        })),
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(body["id"], model_id);
    assert_eq!(body["name"], "Test Model");

    let req = bearer_req(
        "GET",
        &format!("/api/v1/models/model?id={model_id}"),
        &token,
        None,
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["id"], model_id);
}

#[tokio::test]
async fn model_unauthenticated_rejected() {
    let h = harness();
    let req = axum::http::Request::builder()
        .uri("/api/v1/models")
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn missing_model_returns_404() {
    let h = harness();
    let token = auth_token(&h.app).await;
    let req = bearer_req("GET", "/api/v1/models/model?id=no-such-model", &token, None);
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn delete_model() {
    let h = harness();
    let token = auth_token(&h.app).await;
    let model_id = format!("del-{}", uuid::Uuid::now_v7());
    let req = bearer_req(
        "POST",
        "/api/v1/models/create",
        &token,
        Some(json!({"id": model_id, "name": "Del Me"})),
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let req = bearer_req(
        "POST",
        "/api/v1/models/model/delete",
        &token,
        Some(json!({"id": model_id})),
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(body_json(resp).await.as_bool().unwrap());
}

#[tokio::test]
async fn stub_endpoints_return_501() {
    let h = harness();
    let token = auth_token(&h.app).await;
    let req = bearer_req("GET", "/api/v1/models/list", &token, None);
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_IMPLEMENTED);
}
