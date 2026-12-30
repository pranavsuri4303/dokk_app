//! R4 wire-shape tests for the `connections` domain.

use std::sync::Arc;

use serde_json::json;

use crate::auth::AuthSource;
use crate::mock::{BodyKind, MockTransport};
use crate::resources::connections::{
    ConnectionResponse, ConnectionsResource, CreateConnectionRequest, UpdateConnectionRequest,
};
use crate::transport::HttpMethod;

// Synthetic UUIDs — no real email, name, token, or sk-... key.
const CONN_ID: &str = "11111111-1111-4111-a111-111111111111";
const USER_ID: &str = "22222222-2222-4222-a222-222222222222";
const CREATED_AT: &str = "2026-01-01T00:00:00Z";
const UPDATED_AT: &str = "2026-01-02T00:00:00Z";

fn sample_conn_json() -> serde_json::Value {
    json!({
        "id": CONN_ID,
        "user_id": USER_ID,
        "kind": "openai",
        "url": "https://api.example.test/v1",
        "config": null,
        "has_key": false,
        "created_at": CREATED_AT,
        "updated_at": UPDATED_AT
    })
}

fn sample_conn() -> ConnectionResponse {
    ConnectionResponse {
        id: CONN_ID.into(),
        user_id: USER_ID.into(),
        kind: "openai".into(),
        url: "https://api.example.test/v1".into(),
        config: None,
        has_key: false,
        created_at: CREATED_AT.into(),
        updated_at: UPDATED_AT.into(),
    }
}

// --- list ---

#[tokio::test]
async fn list_uses_get_no_query() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/connections",
        200,
        json!([sample_conn_json()]),
    );

    let resource = ConnectionsResource::new(mock.clone(), AuthSource::Anonymous);
    let result = resource.list().await.unwrap();

    assert_eq!(result.len(), 1);
    assert_eq!(result[0], sample_conn());

    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/connections");
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
    assert_eq!(calls[0].body_kind, BodyKind::Empty);
}

#[tokio::test]
async fn list_decodes_rfc3339_timestamps_as_strings() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/connections",
        200,
        json!([sample_conn_json()]),
    );

    let resource = ConnectionsResource::new(mock.clone(), AuthSource::Anonymous);
    let result = resource.list().await.unwrap();

    // Timestamps are RFC3339 strings, not epoch integers.
    assert_eq!(result[0].created_at, CREATED_AT);
    assert_eq!(result[0].updated_at, UPDATED_AT);
}

// --- create ---

#[tokio::test]
async fn create_posts_required_fields() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/connections",
        200,
        sample_conn_json(),
    );

    let resource = ConnectionsResource::new(mock.clone(), AuthSource::Anonymous);
    let req = CreateConnectionRequest {
        kind: "openai".into(),
        url: "https://api.example.test/v1".into(),
        key: None,
        config: None,
    };
    let conn = resource.create(&req).await.unwrap();
    assert_eq!(conn.kind, "openai");

    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, "/api/v1/connections");
    assert_eq!(calls[0].body_kind, BodyKind::Json);

    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["kind"], "openai");
    assert_eq!(body["url"], "https://api.example.test/v1");
    // Optional fields absent when None.
    assert!(!body.as_object().unwrap().contains_key("key"));
    assert!(!body.as_object().unwrap().contains_key("config"));
}

#[tokio::test]
async fn create_includes_optional_key_and_config() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(HttpMethod::Post, "/api/v1/connections", 200, {
        let mut v = sample_conn_json();
        v["has_key"] = json!(true);
        v["config"] = json!({"timeout": 30});
        v
    });

    let resource = ConnectionsResource::new(mock.clone(), AuthSource::Anonymous);
    let req = CreateConnectionRequest {
        kind: "ollama".into(),
        url: "http://localhost.test:11434".into(),
        key: Some("test-credential-value".into()),
        config: Some(json!({"timeout": 30})),
    };
    let conn = resource.create(&req).await.unwrap();
    assert!(conn.has_key);

    let calls = mock.calls();
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["kind"], "ollama");
    assert_eq!(body["key"], "test-credential-value");
    assert_eq!(body["config"], json!({"timeout": 30}));
}

// --- get ---

#[tokio::test]
async fn get_uses_get_with_uuid_path() {
    let mock = Arc::new(MockTransport::new());
    let path = format!("/api/v1/connections/{CONN_ID}");
    mock.canned(HttpMethod::Get, &path, 200, sample_conn_json());

    let resource = ConnectionsResource::new(mock.clone(), AuthSource::Anonymous);
    let conn = resource.get(CONN_ID).await.unwrap();
    assert_eq!(conn.id, CONN_ID);

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, path);
    assert_eq!(calls[0].body_kind, BodyKind::Empty);
}

#[tokio::test]
async fn get_rejects_non_uuid_id() {
    let mock = Arc::new(MockTransport::new());
    let resource = ConnectionsResource::new(mock.clone(), AuthSource::Anonymous);
    let err = resource.get("not-a-uuid").await.unwrap_err();
    assert!(
        matches!(err, crate::error::DokkClientError::InvalidInput(_)),
        "expected InvalidInput, got {err:?}"
    );
    // No request was sent.
    assert_eq!(mock.call_count(), 0);
}

// --- delete ---

#[tokio::test]
async fn delete_uses_delete_method_bare_true_response() {
    let mock = Arc::new(MockTransport::new());
    let path = format!("/api/v1/connections/{CONN_ID}");
    mock.canned_raw(HttpMethod::Delete, &path, 200, "true");

    let resource = ConnectionsResource::new(mock.clone(), AuthSource::Anonymous);
    let result = resource.delete(CONN_ID).await.unwrap();
    assert!(result);

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Delete);
    assert_eq!(calls[0].path, path);
    assert_eq!(calls[0].body_kind, BodyKind::Empty);
}

#[tokio::test]
async fn delete_rejects_non_uuid_id() {
    let mock = Arc::new(MockTransport::new());
    let resource = ConnectionsResource::new(mock.clone(), AuthSource::Anonymous);
    let err = resource.delete("bad-id").await.unwrap_err();
    assert!(matches!(
        err,
        crate::error::DokkClientError::InvalidInput(_)
    ));
    assert_eq!(mock.call_count(), 0);
}

// --- update ---

#[tokio::test]
async fn update_posts_to_slash_update_path() {
    let mock = Arc::new(MockTransport::new());
    let path = format!("/api/v1/connections/{CONN_ID}/update");
    mock.canned(HttpMethod::Post, &path, 200, sample_conn_json());

    let resource = ConnectionsResource::new(mock.clone(), AuthSource::Anonymous);
    let req = UpdateConnectionRequest {
        url: Some("https://new.example.test/v1".into()),
        key: None,
        config: None,
    };
    resource.update(CONN_ID, &req).await.unwrap();

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, path);
    assert_eq!(calls[0].body_kind, BodyKind::Json);

    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["url"], "https://new.example.test/v1");
    // key absent when None (unchanged semantics).
    assert!(!body.as_object().unwrap().contains_key("key"));
}

#[tokio::test]
async fn update_key_empty_string_clears_hash() {
    // `key: Some("")` must appear on the wire so the server clears key_hash.
    let mock = Arc::new(MockTransport::new());
    let path = format!("/api/v1/connections/{CONN_ID}/update");
    mock.canned(HttpMethod::Post, &path, 200, sample_conn_json());

    let resource = ConnectionsResource::new(mock.clone(), AuthSource::Anonymous);
    let req = UpdateConnectionRequest {
        url: None,
        key: Some(String::new()),
        config: None,
    };
    resource.update(CONN_ID, &req).await.unwrap();

    let calls = mock.calls();
    let body = calls[0].body.as_ref().unwrap();
    assert!(body.as_object().unwrap().contains_key("key"));
    assert_eq!(body["key"], "");
}

#[tokio::test]
async fn update_rejects_non_uuid_id() {
    let mock = Arc::new(MockTransport::new());
    let resource = ConnectionsResource::new(mock.clone(), AuthSource::Anonymous);
    let req = UpdateConnectionRequest {
        url: None,
        key: None,
        config: None,
    };
    let err = resource.update("not-uuid", &req).await.unwrap_err();
    assert!(matches!(
        err,
        crate::error::DokkClientError::InvalidInput(_)
    ));
    assert_eq!(mock.call_count(), 0);
}
