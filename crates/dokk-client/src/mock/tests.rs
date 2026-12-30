//! Tests for [`MockTransport`] — canned responses, route matching,
//! auth-route guards, and scripted chunked streams.
//!
//! Every test name and assertion is preserved from the original single-file
//! mock module.

use super::*;
use crate::auth::{AuthSource, SessionTokens};
use crate::error::DokkClientError;
use crate::transport::{HttpMethod, MultipartPart, Transport, TransportBody, TransportRequest};
use futures::StreamExt as _;
use serde_json::Value;

fn session_auth() -> AuthSource {
    AuthSource::Session(SessionTokens {
        session_id: "sess-1".into(),
        access_token: "a".into(),
        refresh_token: None,
        expires_at_unix_ms: 0,
        refresh_expires_at_unix_ms: 0,
    })
}

#[tokio::test]
async fn serves_canned_json_and_records_calls() {
    let mock = MockTransport::new();
    mock.canned_get("/api/v1/ping", serde_json::json!({"ok": true}));
    let resp = mock
        .request(TransportRequest::get("/api/v1/ping", session_auth()))
        .await
        .unwrap();
    let v: Value = resp.json().unwrap();
    assert_eq!(v["ok"], true);
    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].auth, AuthKind::Session);
    assert_eq!(calls[0].path, "/api/v1/ping");
    assert_eq!(calls[0].body_kind, BodyKind::Empty);
    assert_eq!(calls[0].content_type, None);
}

#[tokio::test]
async fn unmatched_route_maps_to_http_404_error() {
    let mock = MockTransport::new();
    let err = mock
        .request(TransportRequest::get("/nope", AuthSource::Anonymous))
        .await
        .unwrap_err();
    assert!(matches!(err, DokkClientError::Http { status: 404, .. }));
}

#[tokio::test]
async fn records_body_kind_content_type_and_headers() {
    let mock = MockTransport::new();
    mock.canned(HttpMethod::Post, "/json", 200, serde_json::json!({}));
    mock.canned(HttpMethod::Post, "/bytes", 200, serde_json::json!({}));
    mock.canned(HttpMethod::Post, "/multi", 200, serde_json::json!({}));
    mock.request(
        TransportRequest::post("/json", AuthSource::Anonymous, serde_json::json!({"a": 1}))
            .with_header("X-Test", "1"),
    )
    .await
    .unwrap();
    mock.request(
        TransportRequest::new(HttpMethod::Post, "/bytes", AuthSource::Anonymous).with_body(
            TransportBody::Bytes {
                content_type: "application/octet-stream".into(),
                bytes: vec![1, 2, 3],
            },
        ),
    )
    .await
    .unwrap();
    mock.request(
        TransportRequest::new(HttpMethod::Post, "/multi", AuthSource::Anonymous).with_body(
            TransportBody::Multipart {
                parts: vec![MultipartPart {
                    name: "file".into(),
                    filename: Some("f.txt".into()),
                    content_type: Some("text/plain".into()),
                    bytes: b"hi".to_vec(),
                }],
            },
        ),
    )
    .await
    .unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].body_kind, BodyKind::Json);
    assert_eq!(calls[0].content_type.as_deref(), Some("application/json"));
    assert_eq!(calls[0].body.as_ref().unwrap()["a"], 1);
    assert_eq!(
        calls[0].headers,
        vec![("X-Test".to_string(), "1".to_string())]
    );
    assert_eq!(calls[1].body_kind, BodyKind::Bytes);
    assert_eq!(
        calls[1].content_type.as_deref(),
        Some("application/octet-stream")
    );
    assert_eq!(
        calls[1].body, None,
        "non-JSON bodies are not parsed as JSON"
    );
    assert_eq!(calls[2].body_kind, BodyKind::Multipart);
    assert!(calls[2]
        .content_type
        .as_deref()
        .unwrap()
        .starts_with("multipart/form-data; boundary="));
}

#[tokio::test]
async fn routes_match_query_pairs_regardless_of_order() {
    let mock = MockTransport::new();
    mock.canned_get("/api/v1/chats/?page=2&limit=60", serde_json::json!([]));
    // Same pairs, different order, built via the query builder.
    let req = TransportRequest::get("/api/v1/chats/", AuthSource::Anonymous)
        .with_query("limit", "60")
        .with_query("page", "2");
    let resp = mock.request(req).await.unwrap();
    let v: Value = resp.json().unwrap();
    assert_eq!(v, serde_json::json!([]));
    let call = &mock.calls()[0];
    assert_eq!(call.path, "/api/v1/chats/");
    assert_eq!(
        call.query,
        vec![
            ("limit".to_string(), "60".to_string()),
            ("page".to_string(), "2".to_string())
        ]
    );
    // Different query values must NOT match.
    let err = mock
        .request(
            TransportRequest::get("/api/v1/chats/", AuthSource::Anonymous).with_query("page", "3"),
        )
        .await
        .unwrap_err();
    assert!(matches!(err, DokkClientError::Http { status: 404, .. }));
}

#[tokio::test]
async fn api_key_never_routes_to_socket_or_session_endpoints() {
    let mock = MockTransport::new();
    for path in [
        "/ws/socket.io/",
        "/api/v1/auths/sessions/requests",
        "/api/v1/auths/sessions/exchange",
        "/api/v1/auths/sessions/refresh",
    ] {
        let err = mock
            .request(TransportRequest::get(
                path,
                AuthSource::ApiKey("sk-test".into()),
            ))
            .await
            .unwrap_err();
        assert!(
            matches!(err, DokkClientError::Auth(ref m) if m.contains("rule 2 violation")),
            "{path}: {err:?}"
        );
    }
    // Session and anonymous credentials are fine on session endpoints;
    // API keys remain fine on ordinary REST.
    mock.canned_get("/api/v1/auths/sessions/requests", serde_json::json!({}));
    mock.canned_get("/api/v1/models", serde_json::json!({}));
    mock.request(TransportRequest::get(
        "/api/v1/auths/sessions/requests",
        AuthSource::Anonymous,
    ))
    .await
    .unwrap();
    mock.request(TransportRequest::get("/api/v1/models", session_auth()))
        .await
        .unwrap();
    mock.request(TransportRequest::get(
        "/api/v1/models",
        AuthSource::ApiKey("sk-test".into()),
    ))
    .await
    .unwrap();
}

#[tokio::test]
async fn scripted_stream_yields_chunks_in_order_and_counts_polls() {
    let mock = MockTransport::new();
    mock.canned_stream(
        HttpMethod::Post,
        "/stream",
        200,
        vec![b"he".to_vec(), b"llo ".to_vec(), b"world".to_vec()],
    );
    let mut stream = mock
        .stream(TransportRequest::new(
            HttpMethod::Post,
            "/stream",
            AuthSource::Anonymous,
        ))
        .await
        .unwrap();
    let mut collected = Vec::new();
    while let Some(chunk) = stream.next().await {
        collected.extend_from_slice(&chunk.unwrap());
    }
    assert_eq!(collected, b"hello world");
    // 3 chunk polls + the final poll that observes end-of-stream.
    assert_eq!(mock.stream_polls(), 4);
    assert_eq!(mock.call_count(), 1);
    assert_eq!(mock.calls()[0].path, "/stream");
}

#[tokio::test]
async fn scripted_stream_can_split_utf8_and_json_tokens() {
    let mock = MockTransport::new();
    // "\u{1F680}" = F0 9F 9A 80, "\u{00E9}" = C3 A9 — both split across
    // chunks, and the JSON token "content" is split too.
    mock.canned_stream(
        HttpMethod::Post,
        "/sse",
        200,
        vec![
            b"data: {\"choices\":[{\"delta\":{\"cont".to_vec(),
            b"ent\":\"\xF0\x9F".to_vec(),
            b"\x9A\x80\xC3".to_vec(),
            b"\xA9\"}}]}\n\n".to_vec(),
        ],
    );
    let mut stream = mock
        .stream(TransportRequest::new(
            HttpMethod::Post,
            "/sse",
            AuthSource::Anonymous,
        ))
        .await
        .unwrap();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        bytes.extend_from_slice(&chunk.unwrap());
    }
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("\u{1F680}\u{00E9}"), "{text}");
    let chunk: crate::completions::ChatChunk =
        serde_json::from_str(text.trim_start_matches("data: ").trim()).unwrap();
    assert_eq!(chunk.delta_text(), "\u{1F680}\u{00E9}");
}

#[tokio::test]
async fn stream_errors_before_returning_on_non_2xx_or_missing_route() {
    let mock = MockTransport::new();
    mock.canned_stream(HttpMethod::Post, "/bad", 500, vec![b"boom".to_vec()]);
    // ByteStream is not Debug, so use `.err()` instead of `unwrap_err`.
    let err = mock
        .stream(TransportRequest::new(
            HttpMethod::Post,
            "/bad",
            AuthSource::Anonymous,
        ))
        .await
        .err()
        .expect("non-2xx stream must error");
    assert!(matches!(err, DokkClientError::Http { status: 500, .. }));
    let err = mock
        .stream(TransportRequest::new(
            HttpMethod::Post,
            "/missing",
            AuthSource::Anonymous,
        ))
        .await
        .err()
        .expect("missing route must error");
    assert!(matches!(err, DokkClientError::Http { status: 404, .. }));
    assert_eq!(mock.stream_polls(), 0);
}

#[tokio::test]
async fn non_scripted_stream_falls_back_to_single_buffered_chunk() {
    let mock = MockTransport::new();
    mock.canned_raw(HttpMethod::Post, "/sse", 200, "data: [DONE]\n\n");
    let chunks: Vec<_> = mock
        .stream(TransportRequest::new(
            HttpMethod::Post,
            "/sse",
            AuthSource::Anonymous,
        ))
        .await
        .unwrap()
        .collect()
        .await;
    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].as_ref().unwrap(), b"data: [DONE]\n\n");
}
