//! [`MockTransport`] — an in-crate [`Transport`] double serving canned
//! JSON and scripted byte streams (audit A20).
//!
//! Public always (not feature-gated) so `dokk-cli` can be smoke-tested
//! offline and downstream tests never touch the network.
//!
//! A20 upgrades: records body kind and content-type per request,
//! query-aware routes, auth-route guard, scripted chunked streams.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::Value;

use crate::error::DokkClientError;
use crate::transport::{
    ensure_success, ByteStream, HttpMethod, Transport, TransportBody, TransportRequest,
    TransportResponse,
};

use super::guard::{guard_auth_route, AuthKind};
use super::routing::{route_matches, split_target, CannedResponse};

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

#[derive(Debug, Default)]
pub(crate) struct Inner {
    pub(crate) routes: Vec<CannedResponse>,
    pub(crate) calls: Vec<RecordedCall>,
    pub(crate) last: Option<(String, Option<Value>)>,
    pub(crate) stream_polls: Arc<AtomicUsize>,
}

/// Programmable fake transport.
#[derive(Debug, Default)]
pub struct MockTransport {
    pub(crate) inner: Mutex<Inner>,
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
    ) -> Result<Option<CannedResponse>, DokkClientError> {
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
    async fn request(&self, req: TransportRequest) -> Result<TransportResponse, DokkClientError> {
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
        .and_then(ensure_success)
    }

    async fn stream(&self, req: TransportRequest) -> Result<ByteStream, DokkClientError> {
        let matched = self.record_and_match(&req)?;
        let Some(route) = matched else {
            return Err(DokkClientError::http(
                404,
                br#"{"detail":"mock: no route"}"#,
            ));
        };
        if !(200..300).contains(&route.status) {
            return Err(DokkClientError::http(route.status, &route.body));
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
