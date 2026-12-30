//! Integration tests for [`dokk_client::DokkClient`] — public API only.
//!
//! These tests must compile against both the current inline `DokkClient` in
//! `lib.rs` AND the post-wiring `mod client;` + `pub use client::DokkClient;`
//! extraction. Only crate-public paths are used.

use dokk_client::completions::COMPLETIONS_PATH;
use dokk_client::completions::{ChatMessage, CompletionRequest, Role};
use dokk_client::error::DokkClientError;
use dokk_client::mock::MockTransport;
use dokk_client::resources;
use dokk_client::transport::HttpMethod;
use dokk_client::{AuthSource, DokkClient, SessionTokens};
use futures::StreamExt as _;
use serde_json::json;
use std::sync::Arc;

const CHAT_UUID: &str = "11111111-2222-4333-8444-555555555555";
const SESSION_UUID: &str = "22222222-3333-4444-8555-666666666666";
/// Synthetic socket.io connection id — deliberately not a UUID, to make
/// any confusion with the PKCE auth-session id visible.
const SOCKET_SID: &str = "sid-xK9pQ2mN7vR4tL8w";

fn client_with(mock: Arc<MockTransport>) -> DokkClient {
    DokkClient::new(
        "https://rocket.test:8443/",
        mock,
        AuthSource::ApiKey("sk-test".into()),
    )
    .unwrap()
}

fn session_client_with(mock: Arc<MockTransport>) -> DokkClient {
    DokkClient::new(
        "https://rocket.test:8443/",
        mock,
        AuthSource::Session(SessionTokens {
            session_id: SESSION_UUID.into(),
            access_token: "access-token".into(),
            refresh_token: None,
            expires_at_unix_ms: i64::MAX,
            refresh_expires_at_unix_ms: i64::MAX,
        }),
    )
    .unwrap()
}

#[test]
fn client_normalizes_base_url() {
    let c = client_with(Arc::new(MockTransport::new()));
    assert_eq!(c.server_url(), "https://rocket.test:8443");
    let c = DokkClient::new(
        "https://x.test/base/",
        Arc::new(MockTransport::new()),
        AuthSource::Anonymous,
    )
    .unwrap();
    assert_eq!(c.server_url(), "https://x.test/base");
}

#[test]
fn client_rejects_bad_urls() {
    assert!(DokkClient::new(
        "ws://x",
        Arc::new(MockTransport::new()),
        AuthSource::Anonymous
    )
    .is_err());
}

#[tokio::test]
async fn chat_thread_flattens_over_transport() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/chats/{CHAT_UUID}"),
        200,
        json!({
            "id": CHAT_UUID,
            "chat": {
                "history": {
                    "currentId": "b",
                    "messages": {
                        "a": { "id": "a", "parentId": null, "childrenIds": ["b"],
                               "role": "user", "content": "q", "timestamp": 5 },
                        "b": { "id": "b", "parentId": "a", "childrenIds": [],
                               "role": "assistant", "content": "r", "timestamp": 6 }
                    }
                }
            },
            "updated_at": 5000,
            "created_at": 4000
        }),
    );
    let client = client_with(mock);
    let thread = client.chat_thread(CHAT_UUID).await.unwrap();
    assert_eq!(
        thread.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        vec!["a", "b"]
    );
}

#[tokio::test]
async fn stream_completion_end_to_end_offline() {
    let mock = Arc::new(MockTransport::new());
    // Scripted chunked stream (A20): the first JSON token is split
    // across the chunk boundary.
    mock.canned_stream(
        HttpMethod::Post,
        COMPLETIONS_PATH,
        200,
        vec![
            b"data: {\"choices\":[{\"delta\":{\"content\":\"He".to_vec(),
            b"y\"}}]}\n\ndata: [DONE]\n\n".to_vec(),
        ],
    );
    let client = session_client_with(mock.clone());
    let req = CompletionRequest::agentic(
        "qwen3.8-flash",
        vec![ChatMessage::new(Role::User, "hi")],
        CHAT_UUID,
        "r1",
        // Caller-supplied socket.io sid (Lane 1.1 will fill this from
        // the realtime client); the PKCE auth-session id must never be
        // substituted here.
        Some(SOCKET_SID.into()),
    );
    let text: String = client
        .stream_completion(req)
        .map(|r| r.expect("chunks decode").delta_text())
        .collect::<Vec<_>>()
        .await
        .concat();
    assert_eq!(text, "Hey");
    // rule 3 quad went over the wire (mock recorded the body):
    let (path, body) = mock.last_body().unwrap();
    assert_eq!(path, COMPLETIONS_PATH);
    let body = body.unwrap();
    assert_eq!(body["chat_id"], CHAT_UUID);
    assert_eq!(body["id"], "r1");
    assert_eq!(body["session_id"], SOCKET_SID);
    assert_ne!(body["session_id"], SESSION_UUID);
    assert_eq!(body["stream"], true);
}

#[tokio::test]
async fn api_key_client_completion_errors_without_transport_call() {
    let mock = Arc::new(MockTransport::new());
    let client = client_with(mock.clone());
    let req = CompletionRequest::agentic(
        "qwen3.8-flash",
        vec![ChatMessage::new(Role::User, "hi")],
        CHAT_UUID,
        "r1",
        None,
    );
    let items: Vec<_> = client.stream_completion(req).collect().await;
    assert_eq!(items.len(), 1);
    assert!(matches!(
        &items[0],
        Err(DokkClientError::NotConfigured(m)) if m.contains("PKCE session required — run dokk login")
    ));
    assert_eq!(mock.call_count(), 0);
}

#[tokio::test]
async fn whoami_returns_identity_json() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/auths/",
        200,
        json!({ "id": "u1", "name": "Pranav", "email": "p@example.test" }),
    );
    let me = client_with(mock).whoami().await.unwrap();
    assert_eq!(me["id"], "u1");
    assert_eq!(me["name"], "Pranav");
}

#[tokio::test]
async fn domain_accessors_delegate_to_resources() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        resources::MODELS_PATH,
        200,
        json!({ "data": [{ "id": "qwen3.8-flash", "name": "Flash" }] }),
    );
    mock.canned(HttpMethod::Get, resources::CHATS_PATH, 200, json!([]));
    mock.canned(
        HttpMethod::Get,
        resources::KNOWLEDGE_PATH,
        200,
        json!({ "items": [], "total": 0 }),
    );
    let client = client_with(mock.clone());
    assert_eq!(client.models().list().await.unwrap()[0].id, "qwen3.8-flash");
    assert_eq!(client.chats().list().await.unwrap().len(), 0);
    assert_eq!(client.knowledge().list().await.unwrap().len(), 0);
    assert_eq!(mock.call_count(), 3);
}

#[tokio::test]
async fn health_probe_uses_anonymous_auth() {
    let mock = Arc::new(MockTransport::new());
    mock.canned_raw(HttpMethod::Get, "/health", 200, "ok");
    let text = client_with(mock.clone()).health().await.unwrap();
    assert_eq!(text, "ok");
    assert_eq!(mock.calls()[0].auth, dokk_client::mock::AuthKind::Anonymous);
}
