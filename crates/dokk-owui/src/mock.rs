//! An in-crate [`Transport`] double serving canned JSON and scripted byte
//! streams (audit A20).
//!
//! Public always (not feature-gated) so `dokk-cli` can be smoke-tested
//! offline and downstream tests never touch the network.
//!
//! A20 upgrades:
//! - records body **kind** and **content-type** per request (not just JSON),
//! - **query-aware routes** (path + query pairs match regardless of order),
//! - **auth-route guard**: an API key presented to a socket/session-only
//!   endpoint is a rule-2 violation and errors loudly,
//! - **scripted chunked streams** that can split UTF-8 multibyte characters
//!   and JSON tokens across chunks, with a poll counter so tests can prove
//!   a stream is never polled after `[DONE]`.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::Value;

use crate::auth::AuthSource;
use crate::error::OwuiError;
use crate::transport::{HttpMethod, Transport, TransportBody, TransportRequest, TransportResponse};

/// A single scripted interaction.
#[derive(Debug, Clone)]
pub struct CannedResponse {
    /// Matched HTTP method.
    pub method: HttpMethod,
    /// Matched path; may carry a query string, which is matched as a pair
    /// multiset (order-insensitive) against the request's query.
    pub path: String,
    /// Status to return.
    pub status: u16,
    /// Body bytes to return (buffered requests, or the single chunk of a
    /// non-scripted stream).
    pub body: Vec<u8>,
    /// Scripted stream chunks, when this route was registered via
    /// [`MockTransport::canned_stream`]. `None` = buffered/single-chunk.
    pub chunks: Option<Vec<Vec<u8>>>,
}

/// Secret-free witness of which body variant a request carried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    /// No body.
    Empty,
    /// `application/json` body.
    Json,
    /// Raw bytes with explicit content type.
    Bytes,
    /// `multipart/form-data` body.
    Multipart,
}

impl From<&TransportBody> for BodyKind {
    fn from(body: &TransportBody) -> Self {
        match body {
            TransportBody::Empty => Self::Empty,
            TransportBody::Json(_) => Self::Json,
            TransportBody::Bytes { .. } => Self::Bytes,
            TransportBody::Multipart { .. } => Self::Multipart,
        }
    }
}

/// Recorded request.
#[derive(Debug, Clone)]
pub struct RecordedCall {
    /// Method seen.
    pub method: HttpMethod,
    /// Path seen, **without** the query string.
    pub path: String,
    /// Query pairs seen, in wire order.
    pub query: Vec<(String, String)>,
    /// JSON body seen, if the request carried a [`TransportBody::Json`].
    pub body: Option<Value>,
    /// Body variant seen.
    pub body_kind: BodyKind,
    /// Content type the body encodes to (`None` for an empty body).
    pub content_type: Option<String>,
    /// Extra headers seen.
    pub headers: Vec<(String, String)>,
    /// Credential variant seen (never the secret material).
    pub auth: AuthKind,
}

/// Secret-free witness of which credential a request carried.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthKind {
    /// Anonymous request.
    Anonymous,
    /// API-key request (`sk-...`).
    ApiKey,
    /// PKCE session request.
    Session,
}

impl From<&AuthSource> for AuthKind {
    fn from(auth: &AuthSource) -> Self {
        match auth {
            AuthSource::Anonymous => Self::Anonymous,
            AuthSource::ApiKey(_) => Self::ApiKey,
            AuthSource::Session(_) => Self::Session,
        }
    }
}

#[derive(Debug, Default)]
struct Inner {
    routes: Vec<CannedResponse>,
    calls: Vec<RecordedCall>,
    last: Option<(String, Option<Value>)>,
    stream_polls: Arc<AtomicUsize>,
}

/// Programmable fake transport.
#[derive(Debug, Default)]
pub struct MockTransport {
    inner: Mutex<Inner>,
}

/// Split a request target into (path, query pairs), percent-decoding the
/// query.
fn split_target(target: &str) -> (String, Vec<(String, String)>) {
    match target.split_once('?') {
        Some((path, query)) => (
            path.to_string(),
            url::form_urlencoded::parse(query.as_bytes())
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect(),
        ),
        None => (target.to_string(), Vec::new()),
    }
}

/// Query-aware route equality: same path, same query pair multiset.
fn route_matches(route: &CannedResponse, method: HttpMethod, target: &str) -> bool {
    if route.method != method {
        return false;
    }
    let (route_path, mut route_query) = split_target(&route.path);
    let (req_path, mut req_query) = split_target(target);
    if route_path != req_path {
        return false;
    }
    route_query.sort();
    req_query.sort();
    route_query == req_query
}

/// Rule-2 guard: `sk-...` API keys must never be presented to socket.io or
/// the native-session endpoints (REST-only credential).
fn guard_auth_route(path: &str, auth: &AuthKind) -> Result<(), OwuiError> {
    let session_or_socket_only =
        path.starts_with("/ws/socket.io") || path.starts_with("/api/v1/auths/sessions/");
    if *auth == AuthKind::ApiKey && session_or_socket_only {
        return Err(OwuiError::Auth(format!(
            "rule 2 violation: API key presented to session/socket-only endpoint `{path}`"
        )));
    }
    Ok(())
}

impl MockTransport {
    /// Empty mock (every request errors as `404` unless scripted).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Script a JSON response for `method` + `path` (query-aware).
    ///
    /// Route matching is first-match-wins over insertion order; scripting
    /// the same method + path again appends a route, it does not override.
    ///
    /// # Panics
    ///
    /// If the internal route table lock was poisoned by a panicking test.
    #[allow(clippy::needless_pass_by_value)] // body is consumed as the canned payload
    pub fn canned(&self, method: HttpMethod, path: &str, status: u16, body: Value) -> &Self {
        self.push_route(CannedResponse {
            method,
            path: path.to_string(),
            status,
            body: body.to_string().into_bytes(),
            chunks: None,
        });
        self
    }

    /// Script a `GET` response.
    ///
    /// # Panics
    ///
    /// If the internal route table lock was poisoned by a panicking test.
    pub fn canned_get(&self, path: &str, body: Value) -> &Self {
        self.canned(HttpMethod::Get, path, 200, body)
    }

    /// Script a raw-body response (e.g. an SSE text fixture).
    ///
    /// # Panics
    ///
    /// If the internal route table lock was poisoned by a panicking test.
    pub fn canned_raw(&self, method: HttpMethod, path: &str, status: u16, body: &str) -> &Self {
        self.push_route(CannedResponse {
            method,
            path: path.to_string(),
            status,
            body: body.as_bytes().to_vec(),
            chunks: None,
        });
        self
    }

    /// Script a **chunked stream** response: [`Transport::stream`] yields
    /// exactly these byte chunks, in order. Chunks may split UTF-8
    /// multibyte characters or JSON tokens — that is the point (A20).
    ///
    /// Route matching is first-match-wins over insertion order; scripting
    /// the same method + path again appends a route, it does not override.
    ///
    /// # Panics
    ///
    /// If the internal route table lock was poisoned by a panicking test.
    #[allow(clippy::needless_pass_by_value)] // chunks are consumed as the script
    pub fn canned_stream(
        &self,
        method: HttpMethod,
        path: &str,
        status: u16,
        chunks: Vec<Vec<u8>>,
    ) -> &Self {
        let body = chunks.concat();
        self.push_route(CannedResponse {
            method,
            path: path.to_string(),
            status,
            body,
            chunks: Some(chunks),
        });
        self
    }

    fn push_route(&self, route: CannedResponse) {
        self.inner
            .lock()
            .expect("mock lock not poisoned")
            .routes
            .push(route);
    }

    /// Number of requests served (buffered and streaming alike).
    ///
    /// # Panics
    ///
    /// If the internal call log lock was poisoned by a panicking test.
    #[must_use]
    pub fn call_count(&self) -> usize {
        self.inner
            .lock()
            .expect("mock lock not poisoned")
            .calls
            .len()
    }

    /// All recorded requests, in order.
    ///
    /// # Panics
    ///
    /// If the internal call log lock was poisoned by a panicking test.
    #[must_use]
    pub fn calls(&self) -> Vec<RecordedCall> {
        self.inner
            .lock()
            .expect("mock lock not poisoned")
            .calls
            .clone()
    }

    /// `(rendered path + query, JSON body)` of the most recent request, if
    /// any. Kept for the pre-A20 assertion style; prefer [`Self::calls`].
    ///
    /// # Panics
    ///
    /// If the internal call log lock was poisoned by a panicking test.
    #[must_use]
    pub fn last_body(&self) -> Option<(String, Option<Value>)> {
        self.inner
            .lock()
            .expect("mock lock not poisoned")
            .last
            .clone()
    }

    /// How many scripted stream chunks have been polled across all
    /// streams. A consumer that stops at `[DONE]` must not advance this
    /// counter past the chunks it actually consumed.
    ///
    /// # Panics
    ///
    /// If the internal lock was poisoned by a panicking test.
    #[must_use]
    pub fn stream_polls(&self) -> usize {
        self.inner
            .lock()
            .expect("mock lock not poisoned")
            .stream_polls
            .load(Ordering::SeqCst)
    }

    /// Record the call, enforce the rule-2 auth-route guard, and find a
    /// matching route.
    fn record_and_match(
        &self,
        req: &TransportRequest,
    ) -> Result<Option<CannedResponse>, OwuiError> {
        let full_path = req.full_path();
        let (path, query) = split_target(&full_path);
        let json_body = req.body.json_value().cloned();
        let content_type = req
            .body
            .encode()
            .ok()
            .flatten()
            .map(|encoded| encoded.content_type);
        let auth = AuthKind::from(&req.auth);
        let mut guard = self.inner.lock().expect("mock lock not poisoned");
        guard.calls.push(RecordedCall {
            method: req.method,
            path: path.clone(),
            query,
            body: json_body.clone(),
            body_kind: BodyKind::from(&req.body),
            content_type,
            headers: req.headers.clone(),
            auth: auth.clone(),
        });
        guard.last = Some((full_path.clone(), json_body));
        guard_auth_route(&path, &auth)?;
        Ok(guard
            .routes
            .iter()
            .find(|r| route_matches(r, req.method, &full_path))
            .cloned())
    }
}

#[async_trait]
impl Transport for MockTransport {
    async fn request(&self, req: TransportRequest) -> Result<TransportResponse, OwuiError> {
        let matched = self.record_and_match(&req)?;
        match matched {
            Some(route) => Ok(TransportResponse {
                status: route.status,
                body: route.body,
            }),
            None => Ok(TransportResponse {
                status: 404,
                body: br#"{"detail":"mock: no route"}"#.to_vec(),
            }),
        }
        .and_then(crate::transport::ensure_success)
    }

    async fn stream(
        &self,
        req: TransportRequest,
    ) -> Result<crate::transport::ByteStream, OwuiError> {
        let matched = self.record_and_match(&req)?;
        let Some(route) = matched else {
            return Err(OwuiError::http(404, br#"{"detail":"mock: no route"}"#));
        };
        if !(200..300).contains(&route.status) {
            return Err(OwuiError::http(route.status, &route.body));
        }
        match route.chunks {
            Some(chunks) => {
                let polls = Arc::clone(
                    &self
                        .inner
                        .lock()
                        .expect("mock lock not poisoned")
                        .stream_polls,
                );
                let stream = futures::stream::unfold(chunks.into_iter(), move |mut iter| {
                    let polls = Arc::clone(&polls);
                    async move {
                        polls.fetch_add(1, Ordering::SeqCst);
                        iter.next().map(|chunk| (Ok(chunk), iter))
                    }
                });
                Ok(Box::pin(stream))
            }
            None => Ok(Box::pin(futures::stream::iter([Ok(route.body)]))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::SessionTokens;
    use crate::transport::MultipartPart;
    use futures::StreamExt as _;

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
        assert!(matches!(err, OwuiError::Http { status: 404, .. }));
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
                TransportRequest::get("/api/v1/chats/", AuthSource::Anonymous)
                    .with_query("page", "3"),
            )
            .await
            .unwrap_err();
        assert!(matches!(err, OwuiError::Http { status: 404, .. }));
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
                matches!(err, OwuiError::Auth(ref m) if m.contains("rule 2 violation")),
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
        // "🚀" = F0 9F 9A 80, "é" = C3 A9 — both split across chunks, and
        // the JSON token "content" is split too.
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
        assert!(text.contains("🚀é"), "{text}");
        let chunk: crate::completions::ChatChunk =
            serde_json::from_str(text.trim_start_matches("data: ").trim()).unwrap();
        assert_eq!(chunk.delta_text(), "🚀é");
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
        assert!(matches!(err, OwuiError::Http { status: 500, .. }));
        let err = mock
            .stream(TransportRequest::new(
                HttpMethod::Post,
                "/missing",
                AuthSource::Anonymous,
            ))
            .await
            .err()
            .expect("missing route must error");
        assert!(matches!(err, OwuiError::Http { status: 404, .. }));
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
}
