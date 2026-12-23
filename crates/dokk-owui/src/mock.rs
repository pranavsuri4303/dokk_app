//! An in-crate [`Transport`] double serving canned JSON.
//!
//! Public always (not feature-gated) so `dokk-cli` can be smoke-tested
//! offline and downstream tests never touch the network.

use std::sync::Mutex;

use async_trait::async_trait;
use serde_json::Value;

use crate::auth::AuthSource;
use crate::error::OwuiError;
use crate::transport::{HttpMethod, Transport, TransportRequest, TransportResponse};

/// A single scripted interaction.
#[derive(Debug, Clone)]
pub struct CannedResponse {
    /// Matched HTTP method.
    pub method: HttpMethod,
    /// Matched path (exact string equality).
    pub path: String,
    /// Status to return.
    pub status: u16,
    /// Body bytes to return.
    pub body: Vec<u8>,
}

/// Recorded request.
#[derive(Debug, Clone)]
pub struct RecordedCall {
    /// Method seen.
    pub method: HttpMethod,
    /// Path seen.
    pub path: String,
    /// Body seen, if any.
    pub body: Option<Value>,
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
}

/// Programmable fake transport.
#[derive(Debug, Default)]
pub struct MockTransport {
    inner: Mutex<Inner>,
}

impl MockTransport {
    /// Empty mock (every request errors as `404` unless scripted).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Script a JSON response for `method` + `path`.
    ///
    /// # Panics
    ///
    /// If the internal route table lock was poisoned by a panicking test.
    #[allow(clippy::needless_pass_by_value)] // body is consumed as the canned payload
    pub fn canned(&self, method: HttpMethod, path: &str, status: u16, body: Value) -> &Self {
        self.inner
            .lock()
            .expect("mock lock not poisoned")
            .routes
            .push(CannedResponse {
                method,
                path: path.to_string(),
                status,
                body: body.to_string().into_bytes(),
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
        self.inner
            .lock()
            .expect("mock lock not poisoned")
            .routes
            .push(CannedResponse {
                method,
                path: path.to_string(),
                status,
                body: body.as_bytes().to_vec(),
            });
        self
    }

    /// Number of requests served.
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

    /// `(path, body)` of the most recent request, if any.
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
}

#[async_trait]
impl Transport for MockTransport {
    async fn request(&self, req: TransportRequest) -> Result<TransportResponse, OwuiError> {
        let matched = {
            let mut guard = self.inner.lock().expect("mock lock not poisoned");
            let full_path = req.full_path();
            let json_body = req.body.json_value().cloned();
            guard.calls.push(RecordedCall {
                method: req.method,
                path: full_path.clone(),
                body: json_body.clone(),
                auth: AuthKind::from(&req.auth),
            });
            guard.last = Some((full_path.clone(), json_body));
            let route = guard
                .routes
                .iter()
                .find(|r| r.method == req.method && r.path == full_path);
            route.cloned()
        };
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::SessionTokens;

    #[tokio::test]
    async fn serves_canned_json_and_records_calls() {
        let mock = MockTransport::new();
        mock.canned_get("/api/v1/ping", serde_json::json!({"ok": true}));
        let resp = mock
            .request(TransportRequest::get(
                "/api/v1/ping",
                AuthSource::Session(SessionTokens {
                    session_id: "sess-1".into(),
                    access_token: "a".into(),
                    refresh_token: None,
                    expires_at_unix_ms: 0,
                    refresh_expires_at_unix_ms: 0,
                }),
            ))
            .await
            .unwrap();
        let v: Value = resp.json().unwrap();
        assert_eq!(v["ok"], true);
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].auth, AuthKind::Session);
        assert_eq!(calls[0].path, "/api/v1/ping");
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
}
