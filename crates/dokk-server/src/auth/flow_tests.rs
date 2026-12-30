//! End-to-end HTTP flow tests for the PKCE session handshake, exercised
//! against [`build_router`] with mock stores via `tower::ServiceExt::oneshot`.
//! These are the deterministic safety net for the auth surface (no LLM review).

use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{Request, StatusCode};
use axum::Router;
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tower::ServiceExt;

use crate::app::{build_router, AppState, StoreSet};
use crate::auth::tokens;
use crate::infra::{
    MockAccessGrantStore, MockApiKeyStore, MockAuxModelStore, MockChatStore, MockCompactionStore,
    MockConfigStore, MockConnectionStore, MockCredentialStore, MockFileStore, MockFolderStore,
    MockGroupStore, MockMcpServerStore, MockMessageStore, MockModelStore, MockPinStore,
    MockPromptStore, MockRealtimeHandle, MockSessionSearchStore, MockSessionStore,
    MockToolServerStore, MockUserStore, MockWorkspaceStore,
};
use crate::store::ApiKeyRecord;

pub(crate) const TEST_SECRET: &str = "test-secret-key-for-jwt-encoding-at-least-256-bits-long!!";
// RFC 7636 Appendix B vector.
pub(crate) const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
pub(crate) const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
pub(crate) const REDIRECT: &str = "http://127.0.0.1:9000/cb";
pub(crate) const STATE: &str = "abcdefghijklmnopqrstuvwxyz012345";

/// Test harness: router + concrete mock handles for direct setup.
pub(crate) struct Harness {
    pub app: Router,
    pub users: Arc<MockUserStore>,
    pub credentials: Arc<MockCredentialStore>,
    pub sessions: Arc<MockSessionStore>,
    pub api_keys: Arc<MockApiKeyStore>,
    pub signup_enabled: Arc<AtomicBool>,
    pub chats: Arc<MockChatStore>,
    pub messages: Arc<MockMessageStore>,
    pub search: Arc<MockSessionSearchStore>,
    pub session_events: Arc<crate::infra::MockEventLogStore>,
}

pub(crate) fn harness() -> Harness {
    let users = Arc::new(MockUserStore::default());
    let credentials = Arc::new(MockCredentialStore::default());
    let sessions = Arc::new(MockSessionStore::default());
    let api_keys = Arc::new(MockApiKeyStore::default());
    let chats = Arc::new(MockChatStore::default());
    let folders = Arc::new(MockFolderStore::default());
    let messages = Arc::new(MockMessageStore::default());
    let models = Arc::new(MockModelStore::default());
    let pins = Arc::new(MockPinStore::default());
    let prompts = Arc::new(MockPromptStore::default());
    let tools = Arc::new(MockToolServerStore::default());
    let files = Arc::new(MockFileStore::default());
    let connections = Arc::new(MockConnectionStore::default());
    let configs = Arc::new(MockConfigStore::default());
    let groups = Arc::new(MockGroupStore::default());
    let access_grants = Arc::new(MockAccessGrantStore::default());
    let realtime = Arc::new(MockRealtimeHandle::default());
    let mcp = Arc::new(MockMcpServerStore::default());
    let workspaces = Arc::new(MockWorkspaceStore::default());
    let search = Arc::new(MockSessionSearchStore::default());
    let session_events = Arc::new(crate::infra::MockEventLogStore::default());
    let compactions = Arc::new(MockCompactionStore::default());
    let aux_models = Arc::new(MockAuxModelStore::default());
    let knowledge = Arc::new(crate::infra::MockKnowledgeStore::new(access_grants.clone()));
    let knowledge_chunks = Arc::new(crate::infra::MockKnowledgeChunkStore::default());
    let signup_enabled = Arc::new(AtomicBool::new(true));
    let state = AppState {
        stores: Arc::new(StoreSet {
            users: users.clone(),
            credentials: credentials.clone(),
            sessions: sessions.clone(),
            api_keys: api_keys.clone(),
            chats: chats.clone(),
            folders,
            messages: messages.clone(),
            models,
            pins,
            prompts,
            tools,
            files,
            connections,
            configs,
            groups,
            access_grants,
            knowledge,
            knowledge_chunks,
            realtime,
            session_events: session_events.clone(),
            approvals: Arc::new(crate::infra::MockApprovalStore::default()),
            mcp: mcp.clone(),
            workspaces: workspaces.clone(),
            search: search.clone(),
            compactions: compactions.clone(),
            aux_models: aux_models.clone(),
        }),
        jwt_secret: TEST_SECRET.into(),
        default_user_role: "pending".into(),
        signup_enabled: signup_enabled.clone(),
        openai_provider: None,
        ollama_provider: None,
    };
    Harness {
        app: build_router(state),
        users,
        credentials,
        sessions,
        api_keys,
        signup_enabled,
        chats,
        messages,
        search,
        session_events,
    }
}

pub(crate) async fn api_key(h: &Harness, user_id: uuid::Uuid) -> String {
    use chrono::Utc;

    let key = format!("sk-test-{}", uuid::Uuid::now_v7().simple());
    h.api_keys
        .insert(ApiKeyRecord {
            id: uuid::Uuid::now_v7(),
            user_id,
            key_hash: crate::auth::sessions_types::sha256_hex(&key),
            hint: Some("test".into()),
            name: Some("flow test".into()),
            expires_at: None,
            last_used_at: None,
            revoked_at: None,
            created_at: Utc::now(),
        })
        .await;
    key
}

pub(crate) async fn send(app: &Router, req: Request<Body>) -> axum::response::Response {
    app.clone().oneshot(req).await.unwrap()
}

pub(crate) async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = axum::body::to_bytes(resp.into_body(), 128 * 1024)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[allow(clippy::needless_pass_by_value)]
pub(crate) fn json_req(method: &str, uri: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

pub(crate) fn bearer_req(
    method: &str,
    uri: &str,
    token: &str,
    body: Option<Value>,
) -> Request<Body> {
    let b = Request::builder()
        .method(method)
        .uri(uri)
        .header("Authorization", format!("Bearer {token}"));
    match body {
        Some(v) => b
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .unwrap(),
        None => b.body(Body::empty()).unwrap(),
    }
}

/// Extract the `dokk_session=<jwt>` pair from a Set-Cookie header value.
pub(crate) fn cookie_pair(set_cookie: &str) -> String {
    set_cookie
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

/// Signup helper: returns (status, body, cookie-pair).
pub(crate) async fn signup(app: &Router, email: &str) -> (StatusCode, Value, String) {
    let req = json_req(
        "POST",
        "/api/v1/auths/signup",
        json!({"email": email, "name": "Test User", "password": "testpass123"}),
    );
    let resp = send(app, req).await;
    let status = resp.status();
    let cookie = resp
        .headers()
        .get(SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .map(cookie_pair)
        .unwrap_or_default();
    (status, body_json(resp).await, cookie)
}

/// Signin helper: returns (status, body, cookie-pair).
pub(crate) async fn signin(
    app: &Router,
    email: &str,
    password: &str,
) -> (StatusCode, Value, String) {
    let req = json_req(
        "POST",
        "/api/v1/auths/signin",
        json!({"email": email, "password": password}),
    );
    let resp = send(app, req).await;
    let status = resp.status();
    let cookie = resp
        .headers()
        .get(SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .map(cookie_pair)
        .unwrap_or_default();
    (status, body_json(resp).await, cookie)
}

/// Open a PKCE request; returns the `session_id` string.
pub(crate) async fn pkce_request(app: &Router, challenge: &str) -> String {
    let req = json_req(
        "POST",
        "/api/v1/auths/sessions/requests",
        json!({"name": "Test Client", "redirect_uri": REDIRECT, "state": STATE, "code_challenge": challenge}),
    );
    let resp = send(app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    body_json(resp).await["session_id"]
        .as_str()
        .unwrap()
        .to_string()
}

/// Approve a PKCE request with the browser cookie; returns the redirect Location.
pub(crate) async fn pkce_authorize(app: &Router, session_id: &str, cookie: &str) -> String {
    let req = Request::builder()
        .method("POST")
        .uri(format!("/api/v1/auths/sessions/{session_id}/authorize"))
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(COOKIE, cookie)
        .body(Body::from("action=approve"))
        .unwrap();
    let resp = send(app, req).await;
    assert!(resp.status().is_redirection(), "authorize should redirect");
    resp.headers()
        .get("Location")
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_string()
}

/// Read a query parameter from a URL.
pub(crate) fn query_param(url: &str, key: &str) -> Option<String> {
    let query = url.split('?').nth(1)?;
    for part in query.split('&') {
        let mut kv = part.splitn(2, '=');
        if kv.next() == Some(key) {
            return kv.next().map(str::to_string);
        }
    }
    None
}

pub(crate) async fn exchange(
    app: &Router,
    session_id: &str,
    code: &str,
    verifier: &str,
) -> axum::response::Response {
    let req = json_req(
        "POST",
        "/api/v1/auths/sessions/exchange",
        json!({"session_id": session_id, "code": code, "code_verifier": verifier, "redirect_uri": REDIRECT}),
    );
    send(app, req).await
}

// ── Test 1: full PKCE happy path ─────────────────────────────────────────

#[tokio::test]
async fn pkce_full_happy_path() {
    let h = harness();
    let (st, _body, _ck) = signup(&h.app, "a@test.local").await;
    assert_eq!(st, StatusCode::OK);
    let (st, signin_body, cookie) = signin(&h.app, "a@test.local", "testpass123").await;
    assert_eq!(st, StatusCode::OK);
    assert!(cookie.starts_with("dokk_session="));
    assert!(signin_body["token"].as_str().is_some());

    let sid = pkce_request(&h.app, CHALLENGE).await;
    let location = pkce_authorize(&h.app, &sid, &cookie).await;
    let code = query_param(&location, "code").expect("code in redirect");
    assert_eq!(query_param(&location, "state").as_deref(), Some(STATE));

    let resp = exchange(&h.app, &sid, &code, VERIFIER).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let creds = body_json(resp).await;
    let access = creds["token"].as_str().unwrap();
    let claims = tokens::decode_token(access, TEST_SECRET).unwrap();
    assert_eq!(claims.token_type, "session");
    assert_eq!(claims.sid, sid);
    let refresh = creds["refresh_token"].as_str().unwrap().to_string();

    // Activated session lives ~90d, not the request's 600s pending window.
    let now = chrono::Utc::now().timestamp();
    assert!(
        creds["refresh_expires_at"].as_i64().unwrap() > now + 89 * 24 * 3600,
        "PKCE session must activate with session_max_age, not the 600s request window"
    );

    // Refresh rotates tokens.
    let req = json_req(
        "POST",
        "/api/v1/auths/sessions/refresh",
        json!({"refresh_token": refresh}),
    );
    let resp = send(&h.app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let rotated = body_json(resp).await;
    assert_ne!(rotated["refresh_token"].as_str().unwrap(), refresh);

    // Replaying the old refresh token fails.
    let req = json_req(
        "POST",
        "/api/v1/auths/sessions/refresh",
        json!({"refresh_token": refresh}),
    );
    let resp = send(&h.app, req).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

// ── Test 2: PKCE negatives ───────────────────────────────────────────────

#[tokio::test]
async fn pkce_code_replay_rejected() {
    let h = harness();
    signup(&h.app, "a@test.local").await;
    let (_, _, cookie) = signin(&h.app, "a@test.local", "testpass123").await;
    let sid = pkce_request(&h.app, CHALLENGE).await;
    let location = pkce_authorize(&h.app, &sid, &cookie).await;
    let code = query_param(&location, "code").unwrap();

    let first = exchange(&h.app, &sid, &code, VERIFIER).await;
    assert_eq!(first.status(), StatusCode::OK);
    let second = exchange(&h.app, &sid, &code, VERIFIER).await;
    assert_eq!(second.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn pkce_expired_code_rejected() {
    use chrono::{Duration, Utc};
    use jsonwebtoken::{encode, EncodingKey, Header};

    let h = harness();
    signup(&h.app, "a@test.local").await;
    let (_, _, cookie) = signin(&h.app, "a@test.local", "testpass123").await;
    let sid = pkce_request(&h.app, CHALLENGE).await;
    pkce_authorize(&h.app, &sid, &cookie).await;

    // Craft a session_code JWT that expired 10 s ago.
    let now = Utc::now();
    let claims = json!({
        "sid": sid, "typ": "session_code",
        "iat": (now - Duration::seconds(70)).timestamp(),
        "exp": (now - Duration::seconds(10)).timestamp(),
    });
    let key = EncodingKey::from_secret(TEST_SECRET.as_bytes()).unwrap();
    let expired = encode(&Header::new(jsonwebtoken::Algorithm::HS256), &claims, &key).unwrap();

    let resp = exchange(&h.app, &sid, &expired, VERIFIER).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn pkce_verifier_mismatch_rejected() {
    let h = harness();
    signup(&h.app, "a@test.local").await;
    let (_, _, cookie) = signin(&h.app, "a@test.local", "testpass123").await;
    let sid = pkce_request(&h.app, CHALLENGE).await;
    let location = pkce_authorize(&h.app, &sid, &cookie).await;
    let code = query_param(&location, "code").unwrap();

    let wrong_verifier = "B".repeat(43);
    let resp = exchange(&h.app, &sid, &code, &wrong_verifier).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn pkce_cross_session_theft_rejected() {
    let h = harness();
    signup(&h.app, "a@test.local").await;
    let (_, _, cookie) = signin(&h.app, "a@test.local", "testpass123").await;
    let sid_a = pkce_request(&h.app, CHALLENGE).await;
    let sid_b = pkce_request(&h.app, CHALLENGE).await;
    let location = pkce_authorize(&h.app, &sid_a, &cookie).await;
    let code_a = query_param(&location, "code").unwrap();

    // Present session A's code against session B's id.
    let resp = exchange(&h.app, &sid_b, &code_a, VERIFIER).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn authorize_without_cookie_rejected() {
    let h = harness();
    signup(&h.app, "a@test.local").await;
    let sid = pkce_request(&h.app, CHALLENGE).await;
    let req = Request::builder()
        .method("POST")
        .uri(format!("/api/v1/auths/sessions/{sid}/authorize"))
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("action=approve"))
        .unwrap();
    let resp = send(&h.app, req).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}
