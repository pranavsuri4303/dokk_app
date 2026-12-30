//! Tests for per-connection model discovery (handler + parsing + upstream).
#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]

use super::discovery::{parse_ollama_models, parse_openai_models};
use crate::auth::flow_tests::{bearer_req, body_json, harness, send, signin, signup};
use axum::http::StatusCode;
use axum::routing::get;
use serde_json::json;
use std::sync::{Arc, Mutex, Once};

const TEST_ENC_KEY: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=";
static ENC_ONCE: Once = Once::new();

fn ensure_encryption_key() {
    ENC_ONCE.call_once(|| {
        std::env::set_var("DOKK_ENCRYPTION_KEY", TEST_ENC_KEY);
    });
}

async fn auth_token(app: &axum::Router, email: &str) -> String {
    signup(app, email).await;
    let (_, body, _) = signin(app, email, "testpass123").await;
    body["token"].as_str().unwrap().to_string()
}

async fn spawn_upstream(router: axum::Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, router).await.unwrap();
    });
    format!("http://{addr}")
}

fn openai_upstream() -> axum::Router {
    axum::Router::new().route(
        "/models",
        get(|| async {
            axum::Json(json!({
                "data": [
                    {"id": "gpt-4", "owned_by": "openai"},
                    {"id": "gpt-3.5-turbo", "owned_by": "openai"}
                ]
            }))
        }),
    )
}

fn keyless_upstream(seen: Arc<Mutex<Option<String>>>) -> axum::Router {
    axum::Router::new().route(
        "/models",
        get(move |headers: axum::http::HeaderMap| {
            let seen = seen.clone();
            async move {
                *seen.lock().unwrap() = headers
                    .get("authorization")
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_string);
                axum::Json(json!({"data": [{"id": "local-llama"}]}))
            }
        }),
    )
}

fn ollama_upstream() -> axum::Router {
    axum::Router::new().route(
        "/api/tags",
        get(|| async { axum::Json(json!({"models": [{"name": "llama3"}, {"name": "mistral"}]})) }),
    )
}

#[test]
fn parse_openai_models_reads_id_and_owned_by() {
    let body = json!({"data": [{"id": "gpt-4", "owned_by": "openai"}, {"id": "x"}]});
    let models = parse_openai_models(&body);
    assert_eq!(models.len(), 2);
    assert_eq!(models[0].id, "gpt-4");
    assert_eq!(models[0].owned_by.as_deref(), Some("openai"));
    assert_eq!(models[1].owned_by, None);
}

#[test]
fn parse_openai_models_empty_data() {
    assert!(parse_openai_models(&json!({})).is_empty());
    assert!(parse_openai_models(&json!({"data": "nope"})).is_empty());
}

#[test]
fn parse_ollama_models_prefixes_ids() {
    let body = json!({"models": [{"name": "llama3"}]});
    let models = parse_ollama_models(&body);
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].id, "ollama:llama3");
    assert_eq!(models[0].name.as_deref(), Some("llama3"));
}

#[tokio::test]
async fn openai_discovery_returns_models_without_leaking_key() {
    ensure_encryption_key();
    let h = harness();
    let token = auth_token(&h.app, "disc-openai@test.local").await;
    let upstream = spawn_upstream(openai_upstream()).await;

    let created = body_json(
        send(
            &h.app,
            bearer_req(
                "POST",
                "/api/v1/connections",
                &token,
                Some(json!({"kind": "openai", "url": upstream, "key": "sk-upstream-secret"})),
            ),
        )
        .await,
    )
    .await;
    let id = created["id"].as_str().unwrap();

    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/connections/{id}/models"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(body["models"].as_array().unwrap().len(), 2);
    assert_eq!(body["models"][0]["id"], "gpt-4");
    assert_eq!(body["models"][0]["owned_by"], "openai");
    assert!(body["truncated"].is_null());
    assert!(!body.to_string().contains("sk-upstream-secret"));
}

#[tokio::test]
async fn ollama_discovery_returns_models() {
    ensure_encryption_key();
    let h = harness();
    let token = auth_token(&h.app, "disc-ollama@test.local").await;
    let upstream = spawn_upstream(ollama_upstream()).await;

    let created = body_json(
        send(
            &h.app,
            bearer_req(
                "POST",
                "/api/v1/connections",
                &token,
                Some(json!({"kind": "ollama", "url": upstream})),
            ),
        )
        .await,
    )
    .await;
    let id = created["id"].as_str().unwrap();

    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/connections/{id}/models"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(body["models"][0]["id"], "ollama:llama3");
    assert_eq!(body["models"][0]["name"], "llama3");
}

#[tokio::test]
async fn openai_discovery_without_key_sends_no_bearer() {
    ensure_encryption_key();
    let h = harness();
    let token = auth_token(&h.app, "disc-keyless@test.local").await;
    let seen = Arc::new(Mutex::new(None));
    let upstream = spawn_upstream(keyless_upstream(seen.clone())).await;
    let created = body_json(
        send(
            &h.app,
            bearer_req(
                "POST",
                "/api/v1/connections",
                &token,
                Some(json!({"kind": "openai", "url": upstream})),
            ),
        )
        .await,
    )
    .await;
    let id = created["id"].as_str().unwrap();
    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/connections/{id}/models"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(body["models"][0]["id"], "local-llama");
    assert!(
        seen.lock().unwrap().is_none(),
        "a keyless connection must not send an Authorization header"
    );
}

#[tokio::test]
async fn mcp_discovery_returns_400() {
    let h = harness();
    let token = auth_token(&h.app, "disc-mcp@test.local").await;
    let created = body_json(
        send(
            &h.app,
            bearer_req(
                "POST",
                "/api/v1/connections",
                &token,
                Some(json!({"kind": "mcp", "url": "https://mcp.example.com"})),
            ),
        )
        .await,
    )
    .await;
    let id = created["id"].as_str().unwrap();
    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/connections/{id}/models"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn discovery_upstream_error_maps_to_502() {
    ensure_encryption_key();
    let h = harness();
    let token = auth_token(&h.app, "disc-err@test.local").await;
    let router = axum::Router::new().route(
        "/models",
        get(|| async { axum::http::StatusCode::UNAUTHORIZED }),
    );
    let upstream = spawn_upstream(router).await;
    let created = body_json(
        send(
            &h.app,
            bearer_req(
                "POST",
                "/api/v1/connections",
                &token,
                Some(json!({"kind": "openai", "url": upstream, "key": "sk-bad"})),
            ),
        )
        .await,
    )
    .await;
    let id = created["id"].as_str().unwrap();
    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/connections/{id}/models"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_GATEWAY);
}
