use super::*;
use crate::error::DokkClientError;
use crate::transport::{Transport, TransportRequest, TransportResponse};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

#[tokio::test]
async fn refresh_session_hits_vendor_path_with_request_id() {
    let mock = MockTransport::new();
    mock.canned(
        HttpMethod::Post,
        SESSION_REFRESH_PATH,
        200,
        json!({
            "session_id": SESSION_UUID,
            "token": "new",
            "token_type": "Bearer",
            "expires_at": 1_800_000_000_i64,
            "refresh_token": "rt-new",
            "refresh_expires_at": 1_900_000_000_i64
        }),
    );
    let t = refresh_session(&mock, "rt").await.unwrap();
    assert_eq!(t.access_token, "new");
    assert_eq!(t.session_id, SESSION_UUID);
    let (path, body) = mock.last_body().unwrap();
    assert_eq!(path, SESSION_REFRESH_PATH);
    let body = body.unwrap();
    assert_eq!(body["refresh_token"], "rt");
    let request_id = body["request_id"].as_str().expect("request_id sent");
    crate::transport::validate_uuid(request_id).unwrap();
}

/// Transport that fails the first request with a network error, then
/// delegates to an inner mock.
struct FlakyTransport {
    mock: MockTransport,
    fail_first: AtomicBool,
    bodies: std::sync::Mutex<Vec<serde_json::Value>>,
}

#[async_trait::async_trait]
impl Transport for FlakyTransport {
    async fn request(&self, req: TransportRequest) -> Result<TransportResponse, DokkClientError> {
        if let Some(body) = req.body.json_value() {
            self.bodies.lock().unwrap().push(body.clone());
        }
        if self.fail_first.swap(false, Ordering::SeqCst) {
            return Err(DokkClientError::Network("connection reset".into()));
        }
        self.mock.request(req).await
    }
}

#[tokio::test]
async fn refresh_retry_reuses_same_request_id() {
    let transport = FlakyTransport {
        mock: MockTransport::new(),
        fail_first: AtomicBool::new(true),
        bodies: std::sync::Mutex::new(Vec::new()),
    };
    transport.mock.canned(
        HttpMethod::Post,
        SESSION_REFRESH_PATH,
        200,
        json!({
            "session_id": SESSION_UUID,
            "token": "new",
            "expires_at": 1_800_000_000_i64
        }),
    );
    let tokens = session_tokens();
    let fresh = refresh_session_with(&transport, &tokens).await.unwrap();
    assert_eq!(fresh.access_token, "new");
    assert_eq!(fresh.refresh_token.as_deref(), Some("secret-refresh-token"));
    let bodies = transport.bodies.lock().unwrap();
    assert_eq!(bodies.len(), 2, "retry must issue exactly one repeat");
    assert_eq!(bodies[0]["request_id"], bodies[1]["request_id"]);
    assert_eq!(bodies[0]["refresh_token"], "secret-refresh-token");
}

/// Transport that records concurrent refresh calls and delays slightly so
/// both tasks contend for the lock.
struct SlowRefreshTransport {
    calls: AtomicUsize,
    session_id: &'static str,
}

#[async_trait::async_trait]
impl Transport for SlowRefreshTransport {
    async fn request(&self, _req: TransportRequest) -> Result<TransportResponse, DokkClientError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        tokio::task::yield_now().await;
        tokio::time::sleep(Duration::from_millis(20)).await;
        let body = json!({
            "session_id": self.session_id,
            "token": "fresh-at",
            "expires_at": now_unix_ms() / 1000 + 3600,
            "refresh_token": "fresh-rt",
            "refresh_expires_at": now_unix_ms() / 1000 + 7200
        })
        .to_string();
        Ok(TransportResponse {
            status: 200,
            body: body.into_bytes(),
        })
    }
}

#[tokio::test]
async fn concurrent_ensure_fresh_is_single_flight() {
    let transport = SlowRefreshTransport {
        calls: AtomicUsize::new(0),
        session_id: "concurrent-session",
    };
    let tokens = SessionTokens {
        session_id: "concurrent-session".into(),
        access_token: "old".into(),
        refresh_token: Some("old-rt".into()),
        expires_at_unix_ms: now_unix_ms() - 1000,
        refresh_expires_at_unix_ms: now_unix_ms() + 60_000,
    };
    let refresher = SessionRefresher::new();
    let (a, b) = tokio::join!(
        refresher.ensure_fresh(&transport, &tokens),
        refresher.ensure_fresh(&transport, &tokens)
    );
    assert_eq!(a.unwrap().access_token, "fresh-at");
    assert_eq!(b.unwrap().access_token, "fresh-at");
    assert_eq!(
        transport.calls.load(Ordering::SeqCst),
        1,
        "single-flight must issue one refresh"
    );
}

#[tokio::test]
async fn concurrent_refresh_with_empty_legacy_session_id_is_single_flight() {
    let transport = SlowRefreshTransport {
        calls: AtomicUsize::new(0),
        session_id: "server-assigned-session",
    };
    let tokens = SessionTokens {
        session_id: String::new(), // legacy stored credential
        access_token: "old".into(),
        refresh_token: Some("legacy-refresh-token-cost".into()),
        expires_at_unix_ms: now_unix_ms() - 1000,
        refresh_expires_at_unix_ms: now_unix_ms() + 60_000,
    };
    let (a, b) = tokio::join!(
        ensure_fresh_session(&transport, &tokens),
        ensure_fresh_session(&transport, &tokens)
    );
    let a = a.unwrap();
    let b = b.unwrap();
    assert_eq!(a.access_token, "fresh-at");
    assert_eq!(b.access_token, "fresh-at");
    assert_eq!(a.session_id, "server-assigned-session");
    assert_eq!(
        transport.calls.load(Ordering::SeqCst),
        1,
        "empty-session legacy credentials must still share the slot"
    );
}

#[tokio::test]
async fn refresher_with_empty_legacy_session_id_is_single_flight() {
    let transport = SlowRefreshTransport {
        calls: AtomicUsize::new(0),
        session_id: "server-assigned-session-2",
    };
    let tokens = SessionTokens {
        session_id: String::new(),
        access_token: "old".into(),
        refresh_token: Some("legacy-refresh-token-helper".into()),
        expires_at_unix_ms: now_unix_ms() - 1000,
        refresh_expires_at_unix_ms: now_unix_ms() + 60_000,
    };
    let refresher = SessionRefresher::new();
    let (a, b) = tokio::join!(
        refresher.ensure_fresh(&transport, &tokens),
        refresher.ensure_fresh(&transport, &tokens)
    );
    assert_eq!(a.unwrap().access_token, "fresh-at");
    assert_eq!(b.unwrap().access_token, "fresh-at");
    assert_eq!(
        transport.calls.load(Ordering::SeqCst),
        1,
        "SessionRefresher must match by slot key, not refreshed session_id"
    );
}

#[tokio::test]
async fn global_ensure_fresh_is_single_flight() {
    let transport = SlowRefreshTransport {
        calls: AtomicUsize::new(0),
        session_id: "global-concurrent-session",
    };
    let tokens = SessionTokens {
        session_id: "global-concurrent-session".into(),
        access_token: "old".into(),
        refresh_token: Some("old-rt".into()),
        expires_at_unix_ms: now_unix_ms() - 1000,
        refresh_expires_at_unix_ms: now_unix_ms() + 60_000,
    };
    let (a, b) = tokio::join!(
        ensure_fresh_session(&transport, &tokens),
        ensure_fresh_session(&transport, &tokens)
    );
    assert_eq!(a.unwrap().access_token, "fresh-at");
    assert_eq!(b.unwrap().access_token, "fresh-at");
    assert_eq!(
        transport.calls.load(Ordering::SeqCst),
        1,
        "single-flight must issue one refresh"
    );
}

#[tokio::test]
async fn ensure_fresh_session_skips_refresh_when_valid() {
    let mock = MockTransport::new();
    let mut tokens = session_tokens();
    tokens.access_token = "still-valid".into();
    tokens.expires_at_unix_ms = now_unix_ms() + 3_600_000 * 2; // 2h out
    let fresh = ensure_fresh_session(&mock, &tokens).await.unwrap();
    assert_eq!(fresh.access_token, "still-valid");
    assert_eq!(mock.call_count(), 0);
}

#[tokio::test]
async fn ensure_fresh_session_errors_without_refresh_token() {
    let mock = MockTransport::new();
    let mut tokens = session_tokens();
    tokens.expires_at_unix_ms = now_unix_ms() - 1000;
    tokens.refresh_token = None;
    let err = ensure_fresh_session(&mock, &tokens).await.unwrap_err();
    assert!(matches!(err, DokkClientError::Auth(_)));
}
