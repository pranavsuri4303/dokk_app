//! Authentication: the split between API keys and native-client PKCE sessions.
//!
//! ## Contract rule 2 (encode this, never work around it)
//!
//! `sk-...` API keys authenticate the REST surface (`/api/v1/...`) but **do
//! not** work on `/ws/socket.io`. Real-time streaming requires an `Open WebUI`
//! *native client* session obtained via PKCE:
//!
//! 1. `POST /api/v1/auths/sessions/requests` with
//!    `{ code_challenge, code_challenge_method: "S256", redirect_uri }` where
//!    `redirect_uri` is a loopback `http://127.0.0.1:{port}/callback`.
//!    The response carries `{ id, challenge, ... }`.
//! 2. The user approves the request in their browser at the returned
//!    authorize URL; the loopback callback receives `?code=...`.
//! 3. `POST /api/v1/auths/sessions/requests/{id}/` exchanges the code for an
//!    access (+refresh) token.
//! 4. The access token is refreshed roughly every 15 minutes via
//!    `POST /api/v1/auths/sessions/token/refresh`.
//!
//! The split is enforced at the type level: [`crate::realtime::Realtime::connect`]
//! accepts `&SessionTokens` — there is no way to hand it an [`AuthSource::ApiKey`].

use std::time::Duration;

use base64::Engine as _;
use rand::Rng as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::error::OwuiError;
use crate::transport::{HttpMethod, Transport, TransportRequest};

/// The default access-token lifetime assumed when the server omits one.
pub const DEFAULT_SESSION_LIFETIME_MS: i64 = 3_600_000;
/// Access tokens are refreshed this far ahead of expiry (rule 2: ~15 minutes).
pub const REFRESH_LEAD_MS: i64 = 15 * 60 * 1000;

/// A credential usable against the `Open WebUI` REST API.
///
/// Only [`AuthSource::Session`] is usable for `/ws/socket.io` (see module
/// docs, contract rule 2).
#[derive(Clone, PartialEq, Eq)]
pub enum AuthSource {
    /// No credential sent (public probes such as `/health`).
    Anonymous,
    /// An `sk-...` API key: REST-only bearer credential.
    ApiKey(String),
    /// A native-client PKCE session: works on REST and socket.io.
    Session(SessionTokens),
}

/// Manual `Debug` so secret material can never be echoed by `{:?}` logging.
impl std::fmt::Debug for AuthSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Anonymous => f.write_str("AuthSource::Anonymous"),
            Self::ApiKey(_) => f.write_str("AuthSource::ApiKey(sk-***)"),
            Self::Session(_) => f.write_str("AuthSource::Session(<redacted>)"),
        }
    }
}

impl AuthSource {
    /// Human-readable, secret-free description of this credential, for
    /// `dokk status` and logs (never echoes key material).
    #[must_use]
    pub fn describe(&self) -> &'static str {
        match self {
            Self::Anonymous => "none",
            Self::ApiKey(_) => "api-key",
            Self::Session(_) => "session",
        }
    }

    /// Whether this credential may be used for REST calls at all.
    #[must_use]
    pub fn is_authenticated(&self) -> bool {
        !matches!(self, Self::Anonymous)
    }
}

/// Tokens issued by the native-client PKCE flow.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionTokens {
    /// Bearer access token for REST and socket.io.
    pub access_token: String,
    /// Refresh token, when the server issued one.
    #[serde(default)]
    pub refresh_token: Option<String>,
    /// Absolute expiry of `access_token` in Unix **milliseconds**.
    pub expires_at_unix_ms: i64,
}

/// Manual `Debug` so token material can never be echoed by `{:?}` logging.
impl std::fmt::Debug for SessionTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionTokens")
            .field("access_token", &"<redacted>")
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "<redacted>"),
            )
            .field("expires_at_unix_ms", &self.expires_at_unix_ms)
            .finish()
    }
}

impl SessionTokens {
    /// Whether the access token is missing, expiring within [`REFRESH_LEAD_MS`],
    /// or expired at `now_ms`.
    #[must_use]
    pub fn refresh_due(&self, now_ms: i64) -> bool {
        self.expires_at_unix_ms - now_ms <= REFRESH_LEAD_MS
    }
}

/// Wire shape accepted by `POST /api/v1/auths/sessions/requests`.
#[derive(Debug, Clone, Serialize)]
pub struct SessionRequestPayload {
    /// Base64url (no padding) S256 hash of the code verifier.
    pub code_challenge: String,
    /// Always `"S256"` for this client.
    pub code_challenge_method: String,
    /// Loopback callback URL, `http://127.0.0.1:{port}/callback`.
    pub redirect_uri: String,
}

/// Response of `POST /api/v1/auths/sessions/requests`.
#[derive(Debug, Clone, Deserialize)]
pub struct SessionRequestResponse {
    /// Server-assigned id of the pending session request.
    pub id: String,
    /// Echoed challenge (undocumented shape — do not rely beyond presence).
    #[serde(default)]
    pub challenge: Option<serde_json::Value>,
}

/// Best-effort parse of the token exchange / refresh responses.
///
/// Field spellings beyond `access_token` are not pinned by the versioned
/// contract; everything else is `#[serde(default)]` per rule 4.
#[derive(Debug, Clone, Deserialize)]
struct RawTokenResponse {
    #[serde(alias = "token")]
    access_token: String,
    #[serde(default, alias = "refreshToken")]
    refresh_token: Option<String>,
    /// Expiry, milliseconds by contract; some routes return seconds.
    #[serde(default, alias = "expires", alias = "expiresAt")]
    expires_at: Option<i64>,
    /// Relative lifetime in seconds, if provided instead of an absolute expiry.
    #[serde(default, alias = "expiresIn")]
    expires_in: Option<i64>,
}

impl RawTokenResponse {
    fn into_tokens(self, now_ms: i64) -> SessionTokens {
        let expires_at_unix_ms = match (self.expires_at, self.expires_in) {
            // Absolute expiry; heuristically normalize seconds → milliseconds.
            (Some(exp), _) if exp > 10_000_000_000_000 => exp,
            (Some(exp_sec), _) => exp_sec * 1000,
            (None, Some(span_sec)) => now_ms + span_sec * 1000,
            (None, None) => now_ms + DEFAULT_SESSION_LIFETIME_MS,
        };
        SessionTokens {
            access_token: self.access_token,
            refresh_token: self.refresh_token,
            expires_at_unix_ms,
        }
    }
}

// ---------------------------------------------------------------------------
// PKCE primitives (platform-neutral, unit-testable)
// ---------------------------------------------------------------------------

/// Unreserved URI characters per RFC 7636 §4.1 (`[A-Za-z0-9-._~]`).
const VERIFIER_CHARSET: &[u8] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
/// Lower bound of a valid `code_verifier` length.
pub const VERIFIER_MIN_LEN: usize = 43;
/// Upper bound of a valid `code_verifier` length.
pub const VERIFIER_MAX_LEN: usize = 128;

/// Generate a random 96-character code verifier (within the 43–128 window).
///
/// # Panics
///
/// Never in practice; only if the OS RNG is unavailable.
#[must_use]
pub fn generate_code_verifier() -> String {
    generate_code_verifier_of(96)
}

/// Generate a random code verifier of `len` chars (clamped to 43..=128).
///
/// # Panics
///
/// Never in practice; only if the OS RNG is unavailable.
#[must_use]
pub fn generate_code_verifier_of(len: usize) -> String {
    let len = len.clamp(VERIFIER_MIN_LEN, VERIFIER_MAX_LEN);
    let mut rng = rand::rng();
    (0..len)
        .map(|_| VERIFIER_CHARSET[rng.random_range(0..VERIFIER_CHARSET.len())] as char)
        .collect()
}

/// Whether `verifier` satisfies the RFC 7636 charset/length constraints.
#[must_use]
pub fn is_valid_code_verifier(verifier: &str) -> bool {
    (VERIFIER_MIN_LEN..=VERIFIER_MAX_LEN).contains(&verifier.len())
        && verifier
            .as_bytes()
            .iter()
            .all(|b| VERIFIER_CHARSET.contains(b))
}

/// `S256` challenge: base64url, no padding, of the SHA-256 digest of the
/// verifier's ASCII bytes.
#[must_use]
pub fn s256_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}

/// URL-safe base64 (no padding) of `len` random bytes — used for the loopback
/// callback `state` parameter.
#[must_use]
pub fn random_state(len: usize) -> String {
    let mut rng = rand::rng();
    let bytes: Vec<u8> = (0..len).map(|_| rng.random()).collect();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Build the browser URL at which the user approves a pending session request.
///
/// x-contract: rocket-server renders the approval page for native-client
/// session requests; only the request `id` and our loopback `redirect_uri`
/// travel in the URL.
#[must_use]
pub fn session_approve_url(server_base: &str, request_id: &str, redirect_uri: &str) -> String {
    let base = server_base.trim_end_matches('/');
    format!(
        "{base}/auth/session/{}",
        form_urlencoded_escape(request_id)
            + "?redirect_uri="
            + &form_urlencoded_escape(redirect_uri)
    )
}

/// Percent-encode a string for use in a query component (minimal, no deps).
#[must_use]
pub fn form_urlencoded_escape(input: &str) -> String {
    url::form_urlencoded::byte_serialize(input.as_bytes()).collect()
}

/// Parse `?a=b&c=d` (with percent-decoding) out of a request target.
#[must_use]
pub fn parse_query_pairs(request_target: &str) -> Vec<(String, String)> {
    let Some((_, query)) = request_target.split_once('?') else {
        return Vec::new();
    };
    url::form_urlencoded::parse(query.as_bytes())
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

// ---------------------------------------------------------------------------
// Session endpoints
// ---------------------------------------------------------------------------

/// Path of the session-request creation endpoint.
pub const SESSION_REQUESTS_PATH: &str = "/api/v1/auths/sessions/requests";
/// Path of the access-token refresh endpoint.
pub const SESSION_REFRESH_PATH: &str = "/api/v1/auths/sessions/token/refresh";

/// `POST /api/v1/auths/sessions/requests` — register a PKCE challenge.
///
/// # Errors
///
/// [`OwuiError::Http`] on non-2xx, [`OwuiError::Network`] for transport
/// failures, [`OwuiError::Decode`] for off-contract JSON.
pub async fn create_session_request(
    transport: &dyn Transport,
    code_challenge: &str,
    redirect_uri: &str,
) -> Result<SessionRequestResponse, OwuiError> {
    let payload = SessionRequestPayload {
        code_challenge: code_challenge.to_string(),
        code_challenge_method: "S256".to_string(),
        redirect_uri: redirect_uri.to_string(),
    };
    let body = serde_json::to_value(&payload)?;
    let req = TransportRequest {
        method: HttpMethod::Post,
        path: SESSION_REQUESTS_PATH.to_string(),
        body: Some(body),
        auth: AuthSource::Anonymous, // unauthenticated bootstrap by design
    };
    let resp = transport.request(req).await?;
    resp.json::<SessionRequestResponse>()
}

/// `POST /api/v1/auths/sessions/requests/{id}/` — exchange the callback code.
///
/// # Errors
///
/// As [`create_session_request`].
pub async fn exchange_session_code(
    transport: &dyn Transport,
    request_id: &str,
    code: &str,
    code_verifier: &str,
) -> Result<SessionTokens, OwuiError> {
    let body = serde_json::json!({
        "code": code,
        "code_verifier": code_verifier,
    });
    let req = TransportRequest {
        method: HttpMethod::Post,
        path: format!("{SESSION_REQUESTS_PATH}/{request_id}/"),
        body: Some(body),
        auth: AuthSource::Anonymous,
    };
    let resp = transport.request(req).await?;
    Ok(resp.json::<RawTokenResponse>()?.into_tokens(now_unix_ms()))
}

/// `POST /api/v1/auths/sessions/token/refresh` — mint a fresh access token.
///
/// # Errors
///
/// As [`create_session_request`]. Returns [`OwuiError::Auth`] when no refresh
/// token is available.
pub async fn refresh_session(
    transport: &dyn Transport,
    refresh_token: &str,
) -> Result<SessionTokens, OwuiError> {
    let body = serde_json::json!({ "refresh_token": refresh_token });
    let req = TransportRequest {
        method: HttpMethod::Post,
        path: SESSION_REFRESH_PATH.to_string(),
        body: Some(body),
        auth: AuthSource::Anonymous,
    };
    let resp = transport.request(req).await?;
    Ok(resp.json::<RawTokenResponse>()?.into_tokens(now_unix_ms()))
}

/// Return the stored session's tokens if they are still valid beyond the
/// refresh window, otherwise refresh them via the stored refresh token.
///
/// # Errors
///
/// [`OwuiError::Auth`] if tokens are expired and no refresh token is stored;
/// other errors as [`refresh_session`].
pub async fn ensure_fresh_session(
    transport: &dyn Transport,
    tokens: &SessionTokens,
) -> Result<SessionTokens, OwuiError> {
    if !tokens.refresh_due(now_unix_ms()) {
        return Ok(tokens.clone());
    }
    match &tokens.refresh_token {
        Some(rt) => refresh_session(transport, rt).await,
        None if tokens.expires_at_unix_ms > now_unix_ms() => Ok(tokens.clone()),
        None => Err(OwuiError::Auth(
            "session expired and no refresh token was issued".into(),
        )),
    }
}

/// Current wall clock in Unix milliseconds (0 before 1970, which cannot happen).
#[must_use]
pub fn now_unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_millis()
        .try_into()
        .unwrap_or(i64::MAX)
}

// ---------------------------------------------------------------------------
// Loopback PkceFlow (native platforms only)
// ---------------------------------------------------------------------------

/// Outcome of a completed [`PkceFlow::start`].
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
pub struct PendingLogin {
    /// URL the user must open and approve in their browser.
    pub authorize_url: String,
    /// Issued session tokens.
    pub tokens: SessionTokens,
}

/// End-to-end native-client PKCE login against an `Open WebUI` server.
#[cfg(not(target_arch = "wasm32"))]
pub struct PkceFlow {
    server_base: String,
    transport: std::sync::Arc<dyn Transport>,
    callback_timeout: Duration,
}

#[cfg(not(target_arch = "wasm32"))]
impl PkceFlow {
    /// New flow targeting `server_base`, using `transport` for REST calls.
    /// `callback_timeout` bounds the wait for the browser loopback callback.
    #[must_use]
    pub fn new(
        server_base: impl Into<String>,
        transport: std::sync::Arc<dyn Transport>,
        callback_timeout: Duration,
    ) -> Self {
        Self {
            server_base: server_base.into(),
            transport,
            callback_timeout,
        }
    }

    /// Run the full flow with no URL notification; see
    /// [`PkceFlow::start_with`] if you need the URL before the wait begins.
    ///
    /// # Errors
    ///
    /// As [`PkceFlow::start_with`].
    pub async fn start(&self) -> Result<PendingLogin, OwuiError> {
        self.start_with(|_| {}).await
    }

    /// Run the full flow: verifier → session request → loopback listener →
    /// user approval → code exchange.
    ///
    /// `show_url` fires as soon as the authorize URL is known, **before** the
    /// blocking wait for the browser callback — the caller must surface it to
    /// the user (the library never opens a browser).
    ///
    /// # Errors
    ///
    /// [`OwuiError::Auth`] when the callback reports an error or times out;
    /// transport/decode errors from the REST steps;
    /// [`OwuiError::Network`] when the loopback listener cannot bind.
    pub async fn start_with(&self, show_url: impl FnOnce(&str)) -> Result<PendingLogin, OwuiError> {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        use tokio::net::TcpListener;

        let verifier = generate_code_verifier();
        let challenge = s256_challenge(&verifier);
        let state = random_state(16);

        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|e| OwuiError::Network(format!("loopback bind failed: {e}")))?;
        let port = listener
            .local_addr()
            .map_err(|e| OwuiError::Network(format!("loopback addr failed: {e}")))?
            .port();
        let redirect_uri = format!("http://127.0.0.1:{port}/callback");

        let session =
            create_session_request(self.transport.as_ref(), &challenge, &redirect_uri).await?;
        let authorize_url = format!(
            "{}&state={}",
            session_approve_url(&self.server_base, &session.id, &redirect_uri),
            form_urlencoded_escape(&state)
        );
        show_url(&authorize_url);

        // Wait for the browser's callback on the loopback socket.
        let (code, received_state) = tokio::time::timeout(self.callback_timeout, async {
            let (mut socket, _) = listener
                .accept()
                .await
                .map_err(|e| OwuiError::Network(format!("callback accept failed: {e}")))?;
            let mut buf = vec![0u8; 8 * 1024];
            let n = socket
                .read(&mut buf)
                .await
                .map_err(|e| OwuiError::Network(format!("callback read failed: {e}")))?;
            let head = String::from_utf8_lossy(&buf[..n]).into_owned();
            let target = request_target(&head)
                .ok_or_else(|| OwuiError::Auth("malformed callback request".into()))?;
            let pairs = parse_query_pairs(target);
            if let Some((_, err)) = pairs.iter().find(|(k, _)| k == "error") {
                return Err(OwuiError::Auth(format!("server denied session: {err}")));
            }
            let code = pairs
                .iter()
                .find(|(k, _)| k == "code")
                .map(|(_, v)| v.clone())
                .ok_or_else(|| OwuiError::Auth("callback carried no `code`".into()))?;
            let state = pairs
                .iter()
                .find(|(k, _)| k == "state")
                .map(|(_, v)| v.clone())
                .unwrap_or_default();
            let _ = socket
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n\
                      <html><body>You may close this tab and return to dokk.</body></html>",
                )
                .await;
            Ok::<(String, String), OwuiError>((code, state))
        })
        .await
        .map_err(|_| OwuiError::Auth("timed out waiting for browser callback".into()))??;

        if received_state != state {
            return Err(OwuiError::Auth(
                "callback state mismatch (possible CSRF)".into(),
            ));
        }

        let tokens =
            exchange_session_code(self.transport.as_ref(), &session.id, &code, &verifier).await?;
        Ok(PendingLogin {
            authorize_url,
            tokens,
        })
    }
}

/// Extract the `request-target` from the first line of an HTTP request.
#[must_use]
pub fn request_target(head: &str) -> Option<&str> {
    head.split_whitespace().nth(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockTransport;
    use serde_json::json;

    const KAT_VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    const KAT_CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";

    #[test]
    fn pkce_s256_known_answer_vector() {
        // RFC 7636 Appendix B.
        assert_eq!(s256_challenge(KAT_VERIFIER), KAT_CHALLENGE);
    }

    #[test]
    fn verifier_length_and_charset() {
        let v = generate_code_verifier();
        assert_eq!(v.len(), 96);
        assert!(is_valid_code_verifier(&v));
        assert!(!is_valid_code_verifier("too short"));
        assert!(!is_valid_code_verifier(&"a".repeat(200)));
        assert!(!is_valid_code_verifier(&"a".repeat(42)));
        assert!(is_valid_code_verifier(&"a".repeat(43)));
        assert!(is_valid_code_verifier(&"a".repeat(128)));
        assert!(!is_valid_code_verifier(&"a".repeat(129)));
        assert!(!is_valid_code_verifier(&("a".repeat(43) + "!")));
    }

    #[test]
    fn challenge_is_base64url_without_padding() {
        let c = s256_challenge(KAT_VERIFIER);
        assert!(!c.contains('='), "S256 challenge must not be padded");
        assert!(!c.contains('+') && !c.contains('/'), "must be url-safe");
    }

    #[test]
    fn refresh_due_uses_15_minute_window() {
        let tokens = SessionTokens {
            access_token: "a".into(),
            refresh_token: Some("r".into()),
            expires_at_unix_ms: 1_000_000_000_000,
        };
        // 16 minutes before expiry → still fresh.
        assert!(!tokens.refresh_due(tokens.expires_at_unix_ms - (REFRESH_LEAD_MS + 60_000)));
        // 14 minutes before expiry → due.
        assert!(tokens.refresh_due(tokens.expires_at_unix_ms - (REFRESH_LEAD_MS - 60_000)));
        // Expired → due.
        assert!(tokens.refresh_due(tokens.expires_at_unix_ms + 1));
    }

    #[test]
    fn token_response_normalizes_expiry_units() {
        let now = 1_700_000_000_000_i64;
        let raw: RawTokenResponse = serde_json::from_value(json!({
            "access_token": "at", "refresh_token": "rt", "expires_at": 1_800_000_000
        }))
        .unwrap();
        assert_eq!(raw.into_tokens(now).expires_at_unix_ms, 1_800_000_000_000);

        let raw: RawTokenResponse = serde_json::from_value(json!({
            "access_token": "at", "expires_in": 3600
        }))
        .unwrap();
        let t = raw.into_tokens(now);
        assert_eq!(t.expires_at_unix_ms, now + 3_600_000);
        assert_eq!(t.refresh_token, None);

        let raw: RawTokenResponse = serde_json::from_value(json!({ "token": "alt" })).unwrap();
        let t = raw.into_tokens(now);
        assert_eq!(t.access_token, "alt");
        assert_eq!(t.expires_at_unix_ms, now + DEFAULT_SESSION_LIFETIME_MS);
    }

    #[tokio::test]
    async fn create_session_request_sends_s256_payload() {
        let mock = MockTransport::new();
        mock.canned(
            HttpMethod::Post,
            SESSION_REQUESTS_PATH,
            200,
            json!({ "id": "req-1", "challenge": "abc" }),
        );
        let resp = create_session_request(&mock, "chg", "http://127.0.0.1:9/callback")
            .await
            .unwrap();
        assert_eq!(resp.id, "req-1");
        let (path, body) = mock.last_body().unwrap();
        assert_eq!(path, SESSION_REQUESTS_PATH);
        let body = body.expect("session request carries a body");
        assert_eq!(body["code_challenge_method"], "S256");
        assert_eq!(body["code_challenge"], "chg");
        assert_eq!(body["redirect_uri"], "http://127.0.0.1:9/callback");
    }

    #[tokio::test]
    async fn refresh_session_hits_documented_path() {
        let mock = MockTransport::new();
        mock.canned(
            HttpMethod::Post,
            SESSION_REFRESH_PATH,
            200,
            json!({ "access_token": "new", "expires_in": 7200 }),
        );
        let t = refresh_session(&mock, "rt").await.unwrap();
        assert_eq!(t.access_token, "new");
        // now + 7200s is solidly in millisecond scale
        assert!(t.expires_at_unix_ms > 1_000_000_000_000);
    }

    #[tokio::test]
    async fn ensure_fresh_session_skips_refresh_when_valid() {
        let mock = MockTransport::new();
        let tokens = SessionTokens {
            access_token: "still-valid".into(),
            refresh_token: Some("rt".into()),
            expires_at_unix_ms: now_unix_ms() + 3_600_000 * 2, // 2h out
        };
        let fresh = ensure_fresh_session(&mock, &tokens).await.unwrap();
        assert_eq!(fresh.access_token, "still-valid");
        assert_eq!(mock.call_count(), 0);
    }

    #[tokio::test]
    async fn ensure_fresh_session_errors_without_refresh_token() {
        let mock = MockTransport::new();
        let tokens = SessionTokens {
            access_token: "dead".into(),
            refresh_token: None,
            expires_at_unix_ms: now_unix_ms() - 1000,
        };
        let err = ensure_fresh_session(&mock, &tokens).await.unwrap_err();
        assert!(matches!(err, OwuiError::Auth(_)));
    }

    #[test]
    fn approve_url_escapes_and_anchors() {
        let url = session_approve_url(
            "https://srv.example/base/",
            "req id/1",
            "http://127.0.0.1:1234/callback",
        );
        assert!(url.starts_with("https://srv.example/base/auth/session/req+id%2F1?redirect_uri="));
        assert!(url.contains("http%3A%2F%2F127.0.0.1%3A1234%2Fcallback"));
    }

    #[test]
    fn request_target_and_query_parsing() {
        let head = "GET /callback?code=abc%20d&state=zz HTTP/1.1\r\nHost: x\r\n\r\n";
        let target = request_target(head).unwrap();
        let pairs = parse_query_pairs(target);
        assert_eq!(
            pairs,
            vec![
                ("code".to_string(), "abc d".to_string()),
                ("state".to_string(), "zz".to_string())
            ]
        );
        assert_eq!(parse_query_pairs("/callback"), Vec::new());
    }
}
