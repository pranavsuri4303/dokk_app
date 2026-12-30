//! Wire-shape tests for the read-only session event log (R4).
use std::sync::Arc;

use serde_json::json;

use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::mock::MockTransport;
use crate::resources::sessions::SessionsResource;
use crate::transport::HttpMethod;

const SESSION_UUID: &str = "22222222-3333-4444-8555-666666666666";

fn events_page_json() -> serde_json::Value {
    json!({
        "events": [
            {
                "id": "01900000-0000-7000-8000-000000000001",
                "sessionId": SESSION_UUID,
                "seq": 0,
                "kind": "tool/call",
                "payload": {
                    "calls": [{ "name": "read_file", "args": { "path": "a.rs" } }]
                },
                "createdAt": "2026-01-02T03:04:05Z"
            },
            {
                "id": "01900000-0000-7000-8000-000000000002",
                "sessionId": SESSION_UUID,
                "seq": 1,
                "kind": "tool/result",
                "payload": { "output": "ok", "isError": false },
                "createdAt": "2026-01-02T03:04:06Z"
            }
        ],
        "nextSeq": 1
    })
}

#[tokio::test]
async fn list_events_parses_page_in_seq_order() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/sessions/{SESSION_UUID}/events"),
        200,
        events_page_json(),
    );
    let res = SessionsResource::new(mock.clone(), AuthSource::Anonymous);
    let page = res.list_events(SESSION_UUID, None).await.unwrap();

    assert_eq!(page.events.len(), 2);
    assert_eq!(page.events[0].seq, 0);
    assert_eq!(page.events[1].seq, 1);
    assert_eq!(page.events[0].id, "01900000-0000-7000-8000-000000000001");
    assert_eq!(page.events[0].session_id, SESSION_UUID);
    assert_eq!(page.events[0].kind, "tool/call");
    assert_eq!(page.events[0].payload["calls"][0]["name"], "read_file");
    assert_eq!(page.events[1].kind, "tool/result");
    assert_eq!(page.events[1].payload["isError"], false);
    assert_eq!(page.events[1].created_at, "2026-01-02T03:04:06Z");
    assert_eq!(page.next_seq, Some(1));

    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/sessions/{SESSION_UUID}/events")
    );
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

#[tokio::test]
async fn list_events_sends_after_seq_and_accepts_null_next_seq() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/sessions/{SESSION_UUID}/events?after_seq=7"),
        200,
        json!({ "events": [], "nextSeq": null }),
    );
    let res = SessionsResource::new(mock.clone(), AuthSource::Anonymous);
    let page = res.list_events(SESSION_UUID, Some(7)).await.unwrap();

    assert_eq!(page.events.len(), 0);
    assert_eq!(page.next_seq, None);

    let calls = mock.calls();
    assert_eq!(
        calls[0].path,
        format!("/api/v1/sessions/{SESSION_UUID}/events")
    );
    assert!(calls[0]
        .query
        .iter()
        .any(|(k, v)| k == "after_seq" && v == "7"));
}

#[tokio::test]
async fn list_events_404_maps_to_http_error() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/sessions/{SESSION_UUID}/events"),
        404,
        json!({ "error": "not-found: no such session" }),
    );
    let res = SessionsResource::new(mock.clone(), AuthSource::Anonymous);
    let err = res.list_events(SESSION_UUID, None).await.unwrap_err();
    assert!(
        matches!(err, DokkClientError::Http { status: 404, .. }),
        "{err:?}"
    );
}

#[tokio::test]
async fn list_events_400_maps_to_http_error() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/sessions/{SESSION_UUID}/events?after_seq=-1"),
        400,
        json!({ "error": "invalid-cursor: after_seq must be >= 0" }),
    );
    let res = SessionsResource::new(mock.clone(), AuthSource::Anonymous);
    let err = res.list_events(SESSION_UUID, Some(-1)).await.unwrap_err();
    assert!(
        matches!(err, DokkClientError::Http { status: 400, .. }),
        "{err:?}"
    );
}

#[tokio::test]
async fn list_events_rejects_non_uuid_session_id_without_request() {
    let mock = Arc::new(MockTransport::new());
    let res = SessionsResource::new(mock.clone(), AuthSource::Anonymous);
    let err = res.list_events("not-a-uuid", None).await.unwrap_err();
    assert!(matches!(err, DokkClientError::InvalidInput(_)), "{err:?}");
    assert!(mock.calls().is_empty());
}
