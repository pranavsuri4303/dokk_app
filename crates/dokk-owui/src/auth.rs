//! Authentication: the split between API keys and native-client PKCE sessions.
//!
//! ## Contract rule 2 (encode this, never work around it)
//!
//! `sk-...` API keys authenticate the REST surface (`/api/v1/...`) but **do
//! not** work on `/ws/socket.io`. Real-time streaming requires an `Open WebUI`
//! *native client* session obtained via PKCE (vendor
//! `routers/sessions.py` + `utils/sessions.py`, v0.14.3):
//!
//! 1. `POST /api/v1/auths/sessions/requests` with
//!    `{ name, redirect_uri, state, code_challenge }` (extra fields forbidden;
//!    `state` 32-256 chars `[A-Za-z0-9_-]`, `code_challenge` exactly 43).
//!    The response is `{ "session_id": "<uuid>" }`.
//! 2. The user approves in their browser at `{base}/auth/sessions/{session_id}`;
//!    the server redirects to `redirect_uri?code=...&state=...`.
//! 3. `POST /api/v1/auths/sessions/exchange` with
//!    `{ session_id, code, code_verifier, redirect_uri }`. The response is
//!    `{ session_id, token, token_type, expires_at, refresh_token,
//!    refresh_expires_at }` where `expires_at`/`refresh_expires_at` are Unix
//!    **seconds**.
//! 4. `POST /api/v1/auths/sessions/refresh` with
//!    `{ refresh_token, request_id? }`; retries reuse the same UUID
//!    `request_id` for idempotency.
//!
//! Native requests must never carry browser markers (`Origin`, `Referer`,
//! `Sec-Fetch-*`, `X-WebUI-Client`, cookies) — the server rejects them for
//! native sessions.
//!
//! The split is enforced at the type level: [`crate::realtime::Realtime::connect`]
//! accepts `&SessionTokens` — there is no way to hand it an [`AuthSource::ApiKey`].

use std::time::Duration;

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

// R7: the RNG-backed helpers and the session-refresh machinery below are
// native-only (`rand`/`getrandom` have no wasm32-unknown-unknown backend
// without a JS bridge). Types, PKCE validation/S256 primitives, and the
// request/exchange endpoints stay ungated; a WASM build wires JS crypto
// later.
#[cfg(not(target_arch = "wasm32"))]
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::fmt::Write as _;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Mutex as StdMutex, OnceLock};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

#[cfg(not(target_arch = "wasm32"))]
use rand::Rng as _;

use crate::error::OwuiError;
use crate::transport::{encode_path_segment, HttpMethod, Transport, TransportRequest};

/// Default access-token lifetime (15 minutes; vendor `ACCESS_TOKEN_MAX_AGE`).
pub const DEFAULT_SESSION_LIFETIME_MS: i64 = 15 * 60 * 1000;
/// Access tokens are refreshed this far ahead of expiry.
pub const REFRESH_LEAD_MS: i64 = 60 * 1000;

/// Human-readable name sent in the session request (`name` is 1-100 chars).
pub const SESSION_REQUEST_NAME: &str = "Dokk";
/// Minimum length of the PKCE `state` parameter.
pub const STATE_MIN_LEN: usize = 32;
/// Maximum length of the PKCE `state` parameter.
pub const STATE_MAX_LEN: usize = 256;
/// Exact length of the S256 `code_challenge` (base64url, no padding).
pub const CODE_CHALLENGE_LEN: usize = 43;

/// A credential usable against the `Open WebUI` REST API.
///
/// Only [`AuthSource::Session`] is usable for `/ws/socket.io` and for
/// completions (see module docs, contract rule 2).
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

    /// The native-client session, if this credential is one.
    #[must_use]
    pub fn session_tokens(&self) -> Option<&SessionTokens> {
        match self {
            Self::Session(tokens) => Some(tokens),
            Self::ApiKey(_) | Self::Anonymous => None,
        }
    }

    /// The PKCE **auth-session** row id, or a clear [`OwuiError::NotConfigured`]
    /// when this is not a session credential.
    ///
    /// Not the completion wire `session_id` (that is the socket.io `sid`,
    /// caller-supplied on `CompletionRequest::session_id`); this is a rule-2
    /// "is this a PKCE session credential" probe and auth bookkeeping value.
    ///
    /// # Errors
    ///
    /// [`OwuiError::NotConfigured`] when no PKCE session is present.
    pub fn session_id(&self) -> Result<&str, OwuiError> {
        match self {
            Self::Session(tokens) if !tokens.session_id.is_empty() => Ok(&tokens.session_id),
            _ => Err(OwuiError::NotConfigured(
                "PKCE session required — run dokk login".into(),
            )),
        }
    }
}

/// Tokens issued by the native-client PKCE flow (vendor `credentials()`).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionTokens {
    /// Server-assigned PKCE **auth-session** row id (vendor `session_id` from
    /// `/api/v1/auths/sessions/requests`). This is NOT the completion request's
    /// `session_id` (the socket.io `sid`, see `completions`) and must never be
    /// sent as that field.
    #[serde(default)]
    pub session_id: String,
    /// Bearer access token for REST and socket.io (vendor `token`).
    pub access_token: String,
    /// Refresh token, when the server issued one.
    #[serde(default)]
    pub refresh_token: Option<String>,
    /// Absolute expiry of `access_token` in Unix **milliseconds**.
    pub expires_at_unix_ms: i64,
    /// Absolute expiry of `refresh_token` in Unix **milliseconds** (`0` when
    /// unknown/omitted).
    #[serde(default)]
    pub refresh_expires_at_unix_ms: i64,
}

/// Manual `Debug` so token material can never be echoed by `{:?}` logging.
impl std::fmt::Debug for SessionTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionTokens")
            .field("session_id", &"<redacted>")
            .field("access_token", &"<redacted>")
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "<redacted>"),
            )
            .field("expires_at_unix_ms", &self.expires_at_unix_ms)
            .field(
                "refresh_expires_at_unix_ms",
                &self.refresh_expires_at_unix_ms,
            )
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

/// Convert vendor Unix **seconds** (`credentials().expires_at`) to Unix
/// milliseconds explicitly. No magnitude heuristic is applied.
#[must_use]
pub fn unix_seconds_to_ms(seconds: i64) -> i64 {
    seconds.saturating_mul(1000)
}

/// Wire shape accepted by `POST /api/v1/auths/sessions/requests` (`extra=forbid`).
#[derive(Debug, Clone, Serialize)]
pub struct SessionRequestPayload {
    /// Human-readable client/device name (1-100 characters).
    pub name: String,
    /// Loopback callback URL, `http://127.0.0.1:{port}/callback`.
    pub redirect_uri: String,
    /// CSRF state (32-256 chars `[A-Za-z0-9_-]`).
    pub state: String,
    /// Base64url (no padding) S256 hash of the code verifier (exactly 43).
    pub code_challenge: String,
}

/// Response of `POST /api/v1/auths/sessions/requests`.
#[derive(Debug, Clone, Deserialize)]
pub struct SessionRequestResponse {
    /// Server-assigned id of the pending session request.
    pub session_id: String,
}

/// Wire credentials returned by exchange and refresh.
#[derive(Clone, Deserialize)]
struct RawCredentials {
    #[serde(default)]
    session_id: Option<String>,
    /// Vendor spells the access token `token`.
    #[serde(rename = "token")]
    access_token: String,
    #[serde(rename = "token_type", default)]
    _token_type: Option<String>,
    /// Unix **seconds** (vendor `int(time.time()) + ACCESS_TOKEN_MAX_AGE`).
    expires_at: i64,
    #[serde(default)]
    refresh_token: Option<String>,
    /// Unix **seconds**.
    #[serde(default)]
    refresh_expires_at: Option<i64>,
}

impl std::fmt::Debug for RawCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RawCredentials")
            .field(
                "session_id",
                &self.session_id.as_ref().map(|_| "<redacted>"),
            )
            .field("access_token", &"<redacted>")
            .field("expires_at", &self.expires_at)
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "<redacted>"),
            )
            .field("refresh_expires_at", &self.refresh_expires_at)
            .finish_non_exhaustive()
    }
}

impl RawCredentials {
    fn into_tokens(
        self,
        prior: Option<&SessionTokens>,
        fallback_session_id: Option<&str>,
    ) -> SessionTokens {
        let session_id = self
            .session_id
            .or_else(|| prior.map(|p| p.session_id.clone()))
            .or_else(|| fallback_session_id.map(str::to_string))
            .unwrap_or_default();
        let refresh_token = self
            .refresh_token
            .or_else(|| prior.and_then(|p| p.refresh_token.clone()));
        let refresh_expires_at_unix_ms = self
            .refresh_expires_at
            .map(unix_seconds_to_ms)
            .or_else(|| prior.map(|p| p.refresh_expires_at_unix_ms))
            .unwrap_or(0);
        SessionTokens {
            session_id,
            access_token: self.access_token,
            refresh_token,
            expires_at_unix_ms: unix_seconds_to_ms(self.expires_at),
            refresh_expires_at_unix_ms,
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
/// Native-only (R7): WASM gets a JS-crypto-backed generator later.
///
/// # Panics
///
/// Never in practice; only if the OS RNG is unavailable.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn generate_code_verifier() -> String {
    generate_code_verifier_of(96)
}

/// Generate a random code verifier of `len` chars (clamped to 43..=128).
///
/// Native-only (R7): WASM gets a JS-crypto-backed generator later.
///
/// # Panics
///
/// Never in practice; only if the OS RNG is unavailable.
#[cfg(not(target_arch = "wasm32"))]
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
/// verifier's ASCII bytes. Always 43 characters ([`CODE_CHALLENGE_LEN`]).
#[must_use]
pub fn s256_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}

/// URL-safe base64 (no padding) of `len` random bytes — used for the loopback
/// callback `state` parameter. `len = 32` yields 43 chars, satisfying the
/// vendor's 32-256 length window.
///
/// Native-only (R7): WASM gets a JS-crypto-backed generator later.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn random_state(len: usize) -> String {
    let mut rng = rand::rng();
    let bytes: Vec<u8> = (0..len).map(|_| rng.random()).collect();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Random canonical UUID v4 string (used for refresh `request_id`).
///
/// Native-only (R7): WASM gets a JS-crypto-backed generator later.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn random_uuid_v4() -> String {
    let mut rng = rand::rng();
    let mut bytes = [0_u8; 16];
    rng.fill(&mut bytes);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = |slice: &[u8]| -> String {
        let mut out = String::with_capacity(slice.len() * 2);
        for byte in slice {
            let _ = write!(&mut out, "{byte:02x}");
        }
        out
    };
    format!(
        "{}-{}-{}-{}-{}",
        hex(&bytes[0..4]),
        hex(&bytes[4..6]),
        hex(&bytes[6..8]),
        hex(&bytes[8..10]),
        hex(&bytes[10..16])
    )
}

/// Build the browser URL at which the user approves a pending session request.
///
/// Vendor approval page: `{base}/auth/sessions/{session_id}` (plural). The
/// session id is a path segment and is percent-encoded, never query-escaped.
#[must_use]
pub fn session_approve_url(server_base: &str, session_id: &str) -> String {
    let base = server_base.trim_end_matches('/');
    format!("{base}/auth/sessions/{}", encode_path_segment(session_id))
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

fn is_state_charset_valid(state: &str) -> bool {
    (STATE_MIN_LEN..=STATE_MAX_LEN).contains(&state.len())
        && state
            .as_bytes()
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

fn is_challenge_charset_valid(challenge: &str) -> bool {
    challenge.len() == CODE_CHALLENGE_LEN
        && challenge
            .as_bytes()
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

// ---------------------------------------------------------------------------
// Session endpoints
// ---------------------------------------------------------------------------

/// Path of the session-request creation endpoint.
pub const SESSION_REQUESTS_PATH: &str = "/api/v1/auths/sessions/requests";
/// Path of the code-for-credentials exchange endpoint.
pub const SESSION_EXCHANGE_PATH: &str = "/api/v1/auths/sessions/exchange";
/// Path of the access-token refresh endpoint.
pub const SESSION_REFRESH_PATH: &str = "/api/v1/auths/sessions/refresh";

fn validate_redirect_uri(redirect_uri: &str) -> Result<(), OwuiError> {
    let parsed = url::Url::parse(redirect_uri).map_err(|_| {
        OwuiError::InvalidInput(
            "redirect_uri must be a loopback http://127.0.0.1:<port> URI".into(),
        )
    })?;
    let valid = parsed.scheme() == "http"
        && parsed.host_str() == Some("127.0.0.1")
        && parsed.port().is_some_and(|port| port != 0)
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.query().is_none()
        && parsed.fragment().is_none();
    if valid {
        Ok(())
    } else {
        Err(OwuiError::InvalidInput(
            "redirect_uri must be a loopback http://127.0.0.1:<port> URI with no userinfo, query, or fragment"
                .into(),
        ))
    }
}

/// `POST /api/v1/auths/sessions/requests` — register a PKCE challenge.
///
/// # Errors
///
/// [`OwuiError::InvalidInput`] when `name`, `state`, or `code_challenge`
/// violate the vendor validation rules; [`OwuiError::Http`] on non-2xx,
/// [`OwuiError::Network`] for transport failures, [`OwuiError::Decode`] for
/// off-contract JSON.
pub async fn create_session_request(
    transport: &dyn Transport,
    name: &str,
    redirect_uri: &str,
    state: &str,
    code_challenge: &str,
) -> Result<SessionRequestResponse, OwuiError> {
    let name_len = name.chars().count();
    if !(1..=100).contains(&name_len) {
        return Err(OwuiError::InvalidInput(
            "session request name must be 1-100 characters".into(),
        ));
    }
    if !is_state_charset_valid(state) {
        return Err(OwuiError::InvalidInput(format!(
            "state must be {STATE_MIN_LEN}-{STATE_MAX_LEN} chars of [A-Za-z0-9_-]"
        )));
    }
    if !is_challenge_charset_valid(code_challenge) {
        return Err(OwuiError::InvalidInput(format!(
            "code_challenge must be exactly {CODE_CHALLENGE_LEN} chars of [A-Za-z0-9_-]"
        )));
    }
    validate_redirect_uri(redirect_uri)?;
    let payload = SessionRequestPayload {
        name: name.to_string(),
        redirect_uri: redirect_uri.to_string(),
        state: state.to_string(),
        code_challenge: code_challenge.to_string(),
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

/// `POST /api/v1/auths/sessions/exchange` — exchange the callback code for
/// session credentials.
///
/// # Errors
///
/// As [`create_session_request`].
pub async fn exchange_session_code(
    transport: &dyn Transport,
    session_id: &str,
    code: &str,
    code_verifier: &str,
    redirect_uri: &str,
) -> Result<SessionTokens, OwuiError> {
    if !is_valid_code_verifier(code_verifier) {
        return Err(OwuiError::InvalidInput(
            "code_verifier must be 43-128 chars of RFC 7636 unreserved characters".into(),
        ));
    }
    let body = serde_json::json!({
        "session_id": session_id,
        "code": code,
        "code_verifier": code_verifier,
        "redirect_uri": redirect_uri,
    });
    let req = TransportRequest {
        method: HttpMethod::Post,
        path: SESSION_EXCHANGE_PATH.to_string(),
        body: Some(body),
        auth: AuthSource::Anonymous,
    };
    let resp = transport.request(req).await?;
    let raw: RawCredentials = resp.json()?;
    Ok(raw.into_tokens(None, Some(session_id)))
}

#[cfg(not(target_arch = "wasm32"))]
async fn post_refresh(
    transport: &dyn Transport,
    refresh_token: &str,
    request_id: &str,
) -> Result<RawCredentials, OwuiError> {
    let body = serde_json::json!({
        "refresh_token": refresh_token,
        "request_id": request_id,
    });
    let req = TransportRequest {
        method: HttpMethod::Post,
        path: SESSION_REFRESH_PATH.to_string(),
        body: Some(body),
        auth: AuthSource::Anonymous,
    };
    let resp = transport.request(req).await?;
    resp.json()
}

#[cfg(not(target_arch = "wasm32"))]
fn is_retryable_refresh_error(err: &OwuiError) -> bool {
    matches!(
        err,
        OwuiError::Network(_)
            | OwuiError::Http {
                status: 500..=599,
                ..
            }
    )
}

/// `POST /api/v1/auths/sessions/refresh` — mint fresh credentials.
///
/// Retries once on network/5xx failures with the **same** UUID `request_id`
/// (vendor refresh is idempotent within the retry window). Preserves the
/// prior `refresh_token` / `session_id` / `refresh_expires_at` when a
/// response omits them.
///
/// # Errors
///
/// [`OwuiError::Auth`] when no refresh token is available; otherwise as
/// [`create_session_request`].
///
/// Native-only (R7): needs the RNG-backed idempotency `request_id`.
#[cfg(not(target_arch = "wasm32"))]
pub async fn refresh_session_with(
    transport: &dyn Transport,
    tokens: &SessionTokens,
) -> Result<SessionTokens, OwuiError> {
    let refresh_token = tokens
        .refresh_token
        .as_deref()
        .ok_or_else(|| OwuiError::Auth("no refresh token stored".into()))?;
    let request_id = random_uuid_v4();
    let first = post_refresh(transport, refresh_token, &request_id).await;
    let raw = match first {
        Ok(raw) => raw,
        Err(err) if is_retryable_refresh_error(&err) => {
            post_refresh(transport, refresh_token, &request_id).await?
        }
        Err(err) => return Err(err),
    };
    Ok(raw.into_tokens(Some(tokens), None))
}

/// `POST /api/v1/auths/sessions/refresh` — compatibility wrapper accepting a
/// bare refresh token.
///
/// # Errors
///
/// As [`refresh_session_with`].
///
/// Native-only (R7): see [`refresh_session_with`].
#[cfg(not(target_arch = "wasm32"))]
pub async fn refresh_session(
    transport: &dyn Transport,
    refresh_token: &str,
) -> Result<SessionTokens, OwuiError> {
    let prior = SessionTokens {
        session_id: String::new(),
        access_token: String::new(),
        refresh_token: Some(refresh_token.to_string()),
        expires_at_unix_ms: 0,
        refresh_expires_at_unix_ms: 0,
    };
    refresh_session_with(transport, &prior).await
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
struct RefreshSlot {
    /// Same key computed by [`session_refresh_key`] from the caller's
    /// credentials; never re-derived from the refreshed tokens' `session_id`
    /// (legacy credentials may have an empty `session_id`).
    key: String,
    tokens: SessionTokens,
    cached_at: Instant,
}

#[cfg(not(target_arch = "wasm32"))]
async fn ensure_fresh_locked(
    slot: &mut Option<RefreshSlot>,
    key: &str,
    transport: &dyn Transport,
    tokens: &SessionTokens,
) -> Result<SessionTokens, OwuiError> {
    let now = now_unix_ms();
    if !tokens.refresh_due(now) {
        return Ok(tokens.clone());
    }
    if let Some(last) = slot.as_ref() {
        if last.key == key && !last.tokens.refresh_due(now) {
            return Ok(last.tokens.clone());
        }
    }
    match &tokens.refresh_token {
        Some(_) => {
            let fresh = refresh_session_with(transport, tokens).await?;
            *slot = Some(RefreshSlot {
                key: key.to_string(),
                tokens: fresh.clone(),
                cached_at: Instant::now(),
            });
            Ok(fresh)
        }
        None if tokens.expires_at_unix_ms > now => Ok(tokens.clone()),
        None => Err(OwuiError::Auth(
            "session expired and no refresh token was issued".into(),
        )),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn session_refresh_key(tokens: &SessionTokens) -> String {
    if !tokens.session_id.is_empty() {
        return tokens.session_id.clone();
    }
    let mut hasher = Sha256::new();
    hasher.update(
        tokens
            .refresh_token
            .as_deref()
            .unwrap_or_default()
            .as_bytes(),
    );
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Retain cached refresh gates for at most this long so tokens are not kept
/// in the static map indefinitely.
#[cfg(not(target_arch = "wasm32"))]
const REFRESH_GATE_TTL: Duration = Duration::from_secs(60 * 60);
/// Upper bound on cached refresh gate entries.
#[cfg(not(target_arch = "wasm32"))]
const MAX_REFRESH_GATES: usize = 64;

#[cfg(not(target_arch = "wasm32"))]
struct RefreshGateState {
    cached: Option<RefreshSlot>,
    created_at: Instant,
}

#[cfg(not(target_arch = "wasm32"))]
impl RefreshGateState {
    fn new() -> Self {
        Self {
            cached: None,
            created_at: Instant::now(),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
type RefreshGate = Arc<tokio::sync::Mutex<RefreshGateState>>;

#[cfg(not(target_arch = "wasm32"))]
static REFRESH_GATES: OnceLock<StdMutex<HashMap<String, RefreshGate>>> = OnceLock::new();

/// Remove stale entries and cap the static gate map. Entries currently locked
/// (a refresh in flight) are never evicted.
#[cfg(not(target_arch = "wasm32"))]
fn prune_refresh_gates(gates: &mut HashMap<String, RefreshGate>) {
    let now = Instant::now();
    let mut stale = Vec::new();
    for (key, gate) in gates.iter() {
        if let Ok(state) = gate.try_lock() {
            let expired = match &state.cached {
                Some(slot) => now.duration_since(slot.cached_at) >= REFRESH_GATE_TTL,
                None => now.duration_since(state.created_at) >= REFRESH_GATE_TTL,
            };
            if expired {
                stale.push(key.clone());
            }
        }
    }
    for key in stale {
        gates.remove(&key);
    }
    while gates.len() >= MAX_REFRESH_GATES {
        let victim = {
            let mut candidates: Vec<(String, Instant)> = Vec::new();
            for (key, gate) in gates.iter() {
                if let Ok(state) = gate.try_lock() {
                    let stamp = state
                        .cached
                        .as_ref()
                        .map_or(state.created_at, |slot| slot.cached_at);
                    candidates.push((key.clone(), stamp));
                }
            }
            candidates
                .into_iter()
                .min_by_key(|(_, stamp)| *stamp)
                .map(|(key, _)| key)
        };
        let Some(victim) = victim else {
            break;
        };
        gates.remove(&victim);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn refresh_gate_for(key: &str) -> RefreshGate {
    let gates = REFRESH_GATES.get_or_init(|| StdMutex::new(HashMap::new()));
    let mut guard = gates.lock().expect("refresh gate map lock");
    prune_refresh_gates(&mut guard);
    if let Some(gate) = guard.get(key) {
        return Arc::clone(gate);
    }
    let gate = Arc::new(tokio::sync::Mutex::new(RefreshGateState::new()));
    guard.insert(key.to_string(), Arc::clone(&gate));
    gate
}

/// Return the stored session's tokens if they are still valid beyond the
/// refresh window, otherwise refresh them via the stored refresh token.
///
/// Concurrent callers for the same session share one in-flight refresh
/// (single-flight via a per-session async lock). The cached gate is pruned
/// after [`REFRESH_GATE_TTL`] and bounded to [`MAX_REFRESH_GATES`] entries.
///
/// # Errors
///
/// [`OwuiError::Auth`] if tokens are expired and no refresh token is stored;
/// other errors as [`refresh_session_with`].
///
/// Native-only (R7): see [`refresh_session_with`].
#[cfg(not(target_arch = "wasm32"))]
pub async fn ensure_fresh_session(
    transport: &dyn Transport,
    tokens: &SessionTokens,
) -> Result<SessionTokens, OwuiError> {
    if !tokens.refresh_due(now_unix_ms()) {
        return Ok(tokens.clone());
    }
    let key = session_refresh_key(tokens);
    let gate = refresh_gate_for(&key);
    let mut state = gate.lock().await;
    ensure_fresh_locked(&mut state.cached, &key, transport, tokens).await
}

/// Reusable single-flight refresh helper for callers that own a long-lived
/// session (CLI/FFI). Concurrent `ensure_fresh` calls serialize on one async
/// lock and share the refreshed tokens.
///
/// Native-only (R7): see [`refresh_session_with`].
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Default)]
pub struct SessionRefresher {
    slot: tokio::sync::Mutex<Option<RefreshSlot>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl SessionRefresher {
    /// New empty refresher.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Ensure `tokens` are fresh, refreshing at most once across concurrent
    /// callers.
    ///
    /// # Errors
    ///
    /// As [`ensure_fresh_session`].
    pub async fn ensure_fresh(
        &self,
        transport: &dyn Transport,
        tokens: &SessionTokens,
    ) -> Result<SessionTokens, OwuiError> {
        let key = session_refresh_key(tokens);
        let mut slot = self.slot.lock().await;
        ensure_fresh_locked(&mut slot, &key, transport, tokens).await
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
#[derive(Clone)]
pub struct PendingLogin {
    /// URL the user must open and approve in their browser.
    pub authorize_url: String,
    /// Issued session tokens.
    pub tokens: SessionTokens,
}

/// Manual redacted `Debug`: `authorize_url` embeds the session id.
#[cfg(not(target_arch = "wasm32"))]
impl std::fmt::Debug for PendingLogin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingLogin")
            .field("authorize_url", &"<redacted>")
            .field("tokens", &self.tokens)
            .finish()
    }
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
        use tokio::net::TcpListener;

        let verifier = generate_code_verifier();
        let challenge = s256_challenge(&verifier);
        let state = random_state(32);

        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|e| OwuiError::Network(format!("loopback bind failed: {e}")))?;
        let port = listener
            .local_addr()
            .map_err(|e| OwuiError::Network(format!("loopback addr failed: {e}")))?
            .port();
        let redirect_uri = format!("http://127.0.0.1:{port}/callback");

        let session = create_session_request(
            self.transport.as_ref(),
            SESSION_REQUEST_NAME,
            &redirect_uri,
            &state,
            &challenge,
        )
        .await?;
        let authorize_url = session_approve_url(&self.server_base, &session.session_id);
        show_url(&authorize_url);

        let code = tokio::time::timeout(self.callback_timeout, await_callback(&listener, &state))
            .await
            .map_err(|_| OwuiError::Auth("timed out waiting for browser callback".into()))??;

        let tokens = exchange_session_code(
            self.transport.as_ref(),
            &session.session_id,
            &code,
            &verifier,
            &redirect_uri,
        )
        .await?;
        Ok(PendingLogin {
            authorize_url,
            tokens,
        })
    }
}

/// Maximum callback request-head size accepted by the loopback listener.
#[cfg(not(target_arch = "wasm32"))]
const MAX_CALLBACK_HEAD_BYTES: usize = 16 * 1024;

#[cfg(not(target_arch = "wasm32"))]
fn find_head_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)
        .or_else(|| buf.windows(2).position(|w| w == b"\n\n").map(|i| i + 2))
}

/// Read a complete HTTP request head (up to and including the blank line),
/// bounded to [`MAX_CALLBACK_HEAD_BYTES`].
#[cfg(not(target_arch = "wasm32"))]
async fn read_http_head(socket: &mut tokio::net::TcpStream) -> Result<String, OwuiError> {
    use tokio::io::AsyncReadExt as _;
    let mut buf = Vec::new();
    loop {
        if let Some(end) = find_head_end(&buf) {
            if end > MAX_CALLBACK_HEAD_BYTES {
                return Err(OwuiError::Auth("callback request headers too large".into()));
            }
            return Ok(String::from_utf8_lossy(&buf[..end]).into_owned());
        }
        if buf.len() >= MAX_CALLBACK_HEAD_BYTES {
            return Err(OwuiError::Auth("callback request headers too large".into()));
        }
        let mut chunk = [0_u8; 1024];
        let n = socket
            .read(&mut chunk)
            .await
            .map_err(|e| OwuiError::Network(format!("callback read failed: {e}")))?;
        if n == 0 {
            return Err(OwuiError::Auth(
                "callback request ended before headers completed".into(),
            ));
        }
        buf.extend_from_slice(&chunk[..n]);
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn write_http_response(socket: &mut tokio::net::TcpStream, status_line: &str, body: &str) {
    use tokio::io::AsyncWriteExt as _;
    let response = format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = socket.write_all(response.as_bytes()).await;
    let _ = socket.shutdown().await;
}

/// Per-connection cap for reading a callback request head so a stalled
/// connection cannot block the legitimate callback.
#[cfg(not(target_arch = "wasm32"))]
const CALLBACK_CONNECTION_TIMEOUT: Duration = Duration::from_secs(5);

/// Accept connections until a complete, valid `GET /callback` request arrives,
/// validating `state` **before** writing any success response.
#[cfg(not(target_arch = "wasm32"))]
async fn await_callback(
    listener: &tokio::net::TcpListener,
    expected_state: &str,
) -> Result<String, OwuiError> {
    loop {
        let (mut socket, _) = listener
            .accept()
            .await
            .map_err(|e| OwuiError::Network(format!("callback accept failed: {e}")))?;
        let Ok(Ok(head)) =
            tokio::time::timeout(CALLBACK_CONNECTION_TIMEOUT, read_http_head(&mut socket)).await
        else {
            write_http_response(&mut socket, "400 Bad Request", "Bad request.").await;
            continue;
        };
        let request_line = head.lines().next().unwrap_or("");
        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap_or("");
        let target = parts.next().unwrap_or("");
        let path = target.split_once('?').map_or(target, |(path, _)| path);
        if method != "GET" || path != "/callback" {
            write_http_response(&mut socket, "404 Not Found", "Not found.").await;
            continue;
        }
        let pairs = parse_query_pairs(target);
        let state = pairs
            .iter()
            .find(|(k, _)| k == "state")
            .map(|(_, v)| v.as_str());
        if state != Some(expected_state) {
            write_http_response(&mut socket, "400 Bad Request", "Invalid state.").await;
            return Err(OwuiError::Auth(
                "callback state mismatch or missing (possible CSRF)".into(),
            ));
        }
        if let Some((_, err)) = pairs.iter().find(|(k, _)| k == "error") {
            write_http_response(&mut socket, "400 Bad Request", "Login denied.").await;
            return Err(OwuiError::Auth(format!("server denied session: {err}")));
        }
        let Some(code) = pairs
            .iter()
            .find(|(k, _)| k == "code")
            .map(|(_, v)| v.clone())
        else {
            write_http_response(&mut socket, "400 Bad Request", "Missing code.").await;
            return Err(OwuiError::Auth("callback carried no `code`".into()));
        };
        write_http_response(
            &mut socket,
            "200 OK",
            "<html><body>You may close this tab and return to dokk.</body></html>",
        )
        .await;
        return Ok(code);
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
    const SESSION_UUID: &str = "11111111-2222-4333-8444-555555555555";

    fn valid_state() -> String {
        random_state(32)
    }

    fn session_tokens() -> SessionTokens {
        SessionTokens {
            session_id: SESSION_UUID.into(),
            access_token: "secret-access-token".into(),
            refresh_token: Some("secret-refresh-token".into()),
            expires_at_unix_ms: 1_000_000_000_000,
            refresh_expires_at_unix_ms: 2_000_000_000_000,
        }
    }

    #[test]
    fn pkce_s256_known_answer_vector() {
        // RFC 7636 Appendix B.
        assert_eq!(s256_challenge(KAT_VERIFIER), KAT_CHALLENGE);
        assert_eq!(s256_challenge(KAT_VERIFIER).len(), CODE_CHALLENGE_LEN);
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
    fn generated_state_satisfies_vendor_window() {
        let state = valid_state();
        assert!(
            (STATE_MIN_LEN..=STATE_MAX_LEN).contains(&state.len()),
            "state len {}",
            state.len()
        );
        assert!(is_state_charset_valid(&state));
    }

    #[test]
    fn random_uuid_v4_is_canonical() {
        let id = random_uuid_v4();
        crate::transport::validate_uuid(&id).unwrap();
        assert_eq!(id.as_bytes()[14], b'4');
        assert!(matches!(id.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
        assert_ne!(id, random_uuid_v4());
    }

    #[test]
    fn refresh_due_uses_configured_lead_window() {
        let mut tokens = session_tokens();
        tokens.expires_at_unix_ms = 1_000_000_000_000;
        // Two minutes before expiry → still fresh.
        assert!(!tokens.refresh_due(tokens.expires_at_unix_ms - (REFRESH_LEAD_MS + 60_000)));
        // Thirty seconds before expiry → due.
        assert!(tokens.refresh_due(tokens.expires_at_unix_ms - 30_000));
        // Expired → due.
        assert!(tokens.refresh_due(tokens.expires_at_unix_ms + 1));
    }

    #[test]
    fn credentials_convert_vendor_seconds_explicitly() {
        let raw: RawCredentials = serde_json::from_value(json!({
            "session_id": SESSION_UUID,
            "token": "at",
            "token_type": "Bearer",
            "expires_at": 1_800_000_000_i64,
            "refresh_token": "rt",
            "refresh_expires_at": 1_900_000_000_i64
        }))
        .unwrap();
        let t = raw.into_tokens(None, None);
        assert_eq!(t.session_id, SESSION_UUID);
        assert_eq!(t.access_token, "at");
        assert_eq!(t.expires_at_unix_ms, 1_800_000_000_000);
        assert_eq!(t.refresh_expires_at_unix_ms, 1_900_000_000_000);
        assert_eq!(t.refresh_token.as_deref(), Some("rt"));
    }

    #[test]
    fn expiry_conversion_is_not_a_magnitude_heuristic() {
        // A seconds value is always multiplied once; a millisecond-looking
        // number is not passed through as-is.
        assert_eq!(unix_seconds_to_ms(10), 10_000);
        assert_eq!(
            unix_seconds_to_ms(20_000_000_000_000_i64),
            20_000_000_000_000_000
        );
        assert_eq!(unix_seconds_to_ms(20_000_000_000_000_000_i64), i64::MAX);
    }

    #[test]
    fn refresh_response_omitting_refresh_token_preserves_prior() {
        let prior = session_tokens();
        let raw: RawCredentials = serde_json::from_value(json!({
            "token": "new-at",
            "expires_at": 1_800_000_000_i64
        }))
        .unwrap();
        let t = raw.into_tokens(Some(&prior), None);
        assert_eq!(t.access_token, "new-at");
        assert_eq!(t.refresh_token.as_deref(), Some("secret-refresh-token"));
        // session_id and refresh_expires_at also fall back to the prior tokens
        assert_eq!(t.session_id, SESSION_UUID);
        assert_eq!(t.refresh_expires_at_unix_ms, 2_000_000_000_000);
    }

    #[tokio::test]
    async fn create_session_request_sends_vendor_payload() {
        let mock = MockTransport::new();
        mock.canned(
            HttpMethod::Post,
            SESSION_REQUESTS_PATH,
            200,
            json!({ "session_id": SESSION_UUID }),
        );
        let state = valid_state();
        let challenge = s256_challenge(KAT_VERIFIER);
        let resp = create_session_request(
            &mock,
            SESSION_REQUEST_NAME,
            "http://127.0.0.1:9/callback",
            &state,
            &challenge,
        )
        .await
        .unwrap();
        assert_eq!(resp.session_id, SESSION_UUID);
        let (path, body) = mock.last_body().unwrap();
        assert_eq!(path, SESSION_REQUESTS_PATH);
        let body = body.expect("session request carries a body");
        assert_eq!(body["name"], SESSION_REQUEST_NAME);
        assert_eq!(body["redirect_uri"], "http://127.0.0.1:9/callback");
        assert_eq!(body["state"], state);
        assert_eq!(body["code_challenge"], challenge);
        // Vendor `extra=forbid`: no code_challenge_method or other fields.
        let obj = body.as_object().unwrap();
        assert_eq!(obj.len(), 4);
        assert!(obj.get("code_challenge_method").is_none());
    }

    #[tokio::test]
    async fn create_session_request_rejects_invalid_fields_locally() {
        let mock = MockTransport::new();
        let challenge = s256_challenge(KAT_VERIFIER);
        let state = valid_state();
        let err = create_session_request(
            &mock,
            SESSION_REQUEST_NAME,
            "http://127.0.0.1:9/callback",
            "short",
            &challenge,
        )
        .await
        .unwrap_err();
        assert!(matches!(err, OwuiError::InvalidInput(_)));
        let bad_challenge = "a".repeat(42);
        let err = create_session_request(
            &mock,
            SESSION_REQUEST_NAME,
            "http://127.0.0.1:9/callback",
            &state,
            &bad_challenge,
        )
        .await
        .unwrap_err();
        assert!(matches!(err, OwuiError::InvalidInput(_)));
        let err =
            create_session_request(&mock, "", "http://127.0.0.1:9/callback", &state, &challenge)
                .await
                .unwrap_err();
        assert!(matches!(err, OwuiError::InvalidInput(_)));
        assert_eq!(mock.call_count(), 0);
    }

    #[tokio::test]
    async fn create_session_request_validates_loopback_redirect_uri() {
        let mock = MockTransport::new();
        let challenge = s256_challenge(KAT_VERIFIER);
        let state = valid_state();
        for bad in [
            "https://127.0.0.1:9/callback",     // not http
            "http://localhost:9/callback",      // not 127.0.0.1
            "http://127.0.0.1/callback",        // no explicit port
            "http://127.0.0.1:0/callback",      // port 0
            "http://user@127.0.0.1:9/callback", // userinfo
            "http://127.0.0.1:9/callback?x=1",  // query
            "http://127.0.0.1:9/callback#frag", // fragment
        ] {
            let err = create_session_request(&mock, SESSION_REQUEST_NAME, bad, &state, &challenge)
                .await
                .unwrap_err();
            assert!(matches!(err, OwuiError::InvalidInput(_)), "{bad}: {err:?}");
        }
        assert_eq!(mock.call_count(), 0);
        mock.canned(
            HttpMethod::Post,
            SESSION_REQUESTS_PATH,
            200,
            json!({ "session_id": SESSION_UUID }),
        );
        create_session_request(
            &mock,
            SESSION_REQUEST_NAME,
            "http://127.0.0.1:43210/callback",
            &state,
            &challenge,
        )
        .await
        .unwrap_or_else(|e| panic!("valid loopback rejected: {e:?}"));
    }

    #[tokio::test]
    async fn exchange_validates_code_verifier_length_and_charset() {
        let mock = MockTransport::new();
        for bad in [
            "short",
            &"a".repeat(42),
            &"a".repeat(129),
            &("a".repeat(43) + "!"),
        ] {
            let err = exchange_session_code(
                &mock,
                SESSION_UUID,
                "code",
                bad,
                "http://127.0.0.1:9/callback",
            )
            .await
            .unwrap_err();
            assert!(matches!(err, OwuiError::InvalidInput(_)), "{bad}: {err:?}");
        }
        assert_eq!(mock.call_count(), 0);
    }

    #[tokio::test]
    async fn exchange_sends_vendor_payload_and_parses_credentials() {
        let mock = MockTransport::new();
        mock.canned(
            HttpMethod::Post,
            SESSION_EXCHANGE_PATH,
            200,
            json!({
                "session_id": SESSION_UUID,
                "token": "access-jwt",
                "token_type": "Bearer",
                "expires_at": 1_800_000_000_i64,
                "refresh_token": "refresh-jwt",
                "refresh_expires_at": 1_900_000_000_i64
            }),
        );
        let verifier = generate_code_verifier();
        let tokens = exchange_session_code(
            &mock,
            SESSION_UUID,
            "code-123",
            &verifier,
            "http://127.0.0.1:9/callback",
        )
        .await
        .unwrap();
        assert_eq!(tokens.session_id, SESSION_UUID);
        assert_eq!(tokens.access_token, "access-jwt");
        assert_eq!(tokens.refresh_token.as_deref(), Some("refresh-jwt"));
        assert_eq!(tokens.expires_at_unix_ms, 1_800_000_000_000);
        assert_eq!(tokens.refresh_expires_at_unix_ms, 1_900_000_000_000);
        let (path, body) = mock.last_body().unwrap();
        assert_eq!(path, SESSION_EXCHANGE_PATH);
        let body = body.unwrap();
        assert_eq!(body["session_id"], SESSION_UUID);
        assert_eq!(body["code"], "code-123");
        assert_eq!(body["code_verifier"], verifier);
        assert_eq!(body["redirect_uri"], "http://127.0.0.1:9/callback");
        assert_eq!(body.as_object().unwrap().len(), 4);
    }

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
        fail_first: std::sync::atomic::AtomicBool,
        bodies: StdMutex<Vec<serde_json::Value>>,
    }

    #[async_trait::async_trait]
    impl Transport for FlakyTransport {
        async fn request(
            &self,
            req: TransportRequest,
        ) -> Result<crate::transport::TransportResponse, OwuiError> {
            if let Some(body) = &req.body {
                self.bodies.lock().unwrap().push(body.clone());
            }
            if self
                .fail_first
                .swap(false, std::sync::atomic::Ordering::SeqCst)
            {
                return Err(OwuiError::Network("connection reset".into()));
            }
            self.mock.request(req).await
        }
    }

    #[tokio::test]
    async fn refresh_retry_reuses_same_request_id() {
        let transport = FlakyTransport {
            mock: MockTransport::new(),
            fail_first: std::sync::atomic::AtomicBool::new(true),
            bodies: StdMutex::new(Vec::new()),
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
        calls: std::sync::atomic::AtomicUsize,
        session_id: &'static str,
    }

    #[async_trait::async_trait]
    impl Transport for SlowRefreshTransport {
        async fn request(
            &self,
            _req: TransportRequest,
        ) -> Result<crate::transport::TransportResponse, OwuiError> {
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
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
            Ok(crate::transport::TransportResponse {
                status: 200,
                body: body.into_bytes(),
            })
        }
    }

    #[tokio::test]
    async fn concurrent_ensure_fresh_is_single_flight() {
        let transport = SlowRefreshTransport {
            calls: std::sync::atomic::AtomicUsize::new(0),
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
            transport.calls.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "single-flight must issue one refresh"
        );
    }

    #[tokio::test]
    async fn concurrent_refresh_with_empty_legacy_session_id_is_single_flight() {
        let transport = SlowRefreshTransport {
            calls: std::sync::atomic::AtomicUsize::new(0),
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
            transport.calls.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "empty-session legacy credentials must still share the slot"
        );
    }

    #[tokio::test]
    async fn refresher_with_empty_legacy_session_id_is_single_flight() {
        let transport = SlowRefreshTransport {
            calls: std::sync::atomic::AtomicUsize::new(0),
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
            transport.calls.load(std::sync::atomic::Ordering::SeqCst),
            1,
            "SessionRefresher must match by slot key, not refreshed session_id"
        );
    }

    #[tokio::test]
    async fn global_ensure_fresh_is_single_flight() {
        let transport = SlowRefreshTransport {
            calls: std::sync::atomic::AtomicUsize::new(0),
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
            transport.calls.load(std::sync::atomic::Ordering::SeqCst),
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
        assert!(matches!(err, OwuiError::Auth(_)));
    }

    #[test]
    fn approve_url_uses_plural_sessions_and_path_encoding() {
        let url = session_approve_url("https://srv.example/base/", "req id/1");
        assert_eq!(url, "https://srv.example/base/auth/sessions/req%20id%2F1");
        assert!(!url.contains('?'));
    }

    #[test]
    fn auth_source_session_id_requires_pkce_session() {
        let session = AuthSource::Session(session_tokens());
        assert_eq!(session.session_id().unwrap(), SESSION_UUID);
        let err = AuthSource::ApiKey("sk-test".into())
            .session_id()
            .unwrap_err();
        assert!(
            matches!(err, OwuiError::NotConfigured(ref m) if m.contains("PKCE session required — run dokk login"))
        );
    }

    #[test]
    fn raw_credentials_and_pending_login_debug_redact_secrets() {
        let raw: RawCredentials = serde_json::from_value(json!({
            "session_id": SESSION_UUID,
            "token": "raw-access-secret",
            "token_type": "Bearer",
            "expires_at": 1_800_000_000_i64,
            "refresh_token": "raw-refresh-secret"
        }))
        .unwrap();
        let dbg = format!("{raw:?}");
        for secret in ["raw-access-secret", "raw-refresh-secret", SESSION_UUID] {
            assert!(!dbg.contains(secret), "leaked {secret} in {dbg}");
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let pending = PendingLogin {
                authorize_url: format!("https://srv.example/auth/sessions/{SESSION_UUID}"),
                tokens: session_tokens(),
            };
            let dbg = format!("{pending:?}");
            for secret in [SESSION_UUID, "secret-access-token", "secret-refresh-token"] {
                assert!(!dbg.contains(secret), "leaked {secret} in {dbg}");
            }
        }
    }

    #[test]
    fn token_debug_never_leaks_material() {
        let dbg = format!("{:?}", session_tokens());
        assert!(!dbg.contains("secret-access-token"), "{dbg}");
        assert!(!dbg.contains("secret-refresh-token"), "{dbg}");
        assert!(!dbg.contains(SESSION_UUID), "{dbg}");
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

    #[cfg(not(target_arch = "wasm32"))]
    mod loopback_tests {
        use super::*;
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        use tokio::net::{TcpListener, TcpStream};

        fn flow_mock() -> Arc<MockTransport> {
            let mock = Arc::new(MockTransport::new());
            mock.canned(
                HttpMethod::Post,
                SESSION_REQUESTS_PATH,
                200,
                json!({ "session_id": SESSION_UUID }),
            );
            mock.canned(
                HttpMethod::Post,
                SESSION_EXCHANGE_PATH,
                200,
                json!({
                    "session_id": SESSION_UUID,
                    "token": "access-jwt",
                    "token_type": "Bearer",
                    "expires_at": 1_800_000_000_i64,
                    "refresh_token": "refresh-jwt",
                    "refresh_expires_at": 1_900_000_000_i64
                }),
            );
            mock
        }

        fn redirect_uri_from_mock(mock: &MockTransport) -> (String, String) {
            let (_, body) = mock.last_body().unwrap();
            let body = body.unwrap();
            (
                body["redirect_uri"].as_str().unwrap().to_string(),
                body["state"].as_str().unwrap().to_string(),
            )
        }

        async fn send_raw(addr: &str, request: &str) -> String {
            let mut socket = TcpStream::connect(addr).await.unwrap();
            socket.write_all(request.as_bytes()).await.unwrap();
            let mut response = Vec::new();
            socket.read_to_end(&mut response).await.unwrap();
            String::from_utf8_lossy(&response).into_owned()
        }

        fn addr_from_redirect(uri: &str) -> String {
            uri.trim_start_matches("http://")
                .split('/')
                .next()
                .unwrap()
                .to_string()
        }

        #[tokio::test]
        async fn pkce_flow_loops_past_non_callback_and_exchanges() {
            let mock = flow_mock();
            let flow = PkceFlow::new("https://srv.example", mock.clone(), Duration::from_secs(5));
            let (tx, rx) = tokio::sync::oneshot::channel();
            let handle = tokio::spawn(async move {
                flow.start_with(|url| {
                    let _ = tx.send(url.to_string());
                })
                .await
            });
            let authorize_url = rx.await.unwrap();
            assert_eq!(
                authorize_url,
                format!("https://srv.example/auth/sessions/{SESSION_UUID}")
            );
            let (redirect_uri, state) = redirect_uri_from_mock(&mock);
            let addr = addr_from_redirect(&redirect_uri);

            // Noise request must not end the flow.
            let noise = send_raw(
                &addr,
                "GET /favicon.ico HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
            )
            .await;
            assert!(noise.starts_with("HTTP/1.1 404"), "{noise}");

            // Split the valid callback headers across two writes.
            let mut socket = TcpStream::connect(&addr).await.unwrap();
            socket
                .write_all(b"GET /callback?code=abc&state=")
                .await
                .unwrap();
            socket.write_all(state.as_bytes()).await.unwrap();
            socket
                .write_all(b" HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
                .await
                .unwrap();
            let mut response = Vec::new();
            socket.read_to_end(&mut response).await.unwrap();
            let response = String::from_utf8_lossy(&response);
            assert!(response.starts_with("HTTP/1.1 200"), "{response}");

            let pending = handle.await.unwrap().unwrap();
            assert_eq!(pending.tokens.session_id, SESSION_UUID);
            assert_eq!(pending.tokens.access_token, "access-jwt");
            assert_eq!(pending.tokens.refresh_token.as_deref(), Some("refresh-jwt"));
        }

        #[tokio::test]
        async fn pkce_flow_rejects_state_mismatch_before_success() {
            let mock = flow_mock();
            let flow = PkceFlow::new("https://srv.example", mock.clone(), Duration::from_secs(5));
            let (tx, rx) = tokio::sync::oneshot::channel();
            let handle = tokio::spawn(async move {
                flow.start_with(|url| {
                    let _ = tx.send(url.to_string());
                })
                .await
            });
            let _ = rx.await.unwrap();
            let (redirect_uri, _state) = redirect_uri_from_mock(&mock);
            let addr = addr_from_redirect(&redirect_uri);
            let response = send_raw(
                &addr,
                "GET /callback?code=abc&state=wrong HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
            )
            .await;
            assert!(response.starts_with("HTTP/1.1 400"), "{response}");
            assert!(!response.starts_with("HTTP/1.1 200"));
            let err = handle.await.unwrap().unwrap_err();
            assert!(matches!(err, OwuiError::Auth(_)), "{err:?}");
            // Exchange was never called.
            assert_eq!(mock.call_count(), 1);
        }

        #[tokio::test]
        async fn pkce_flow_rejects_missing_state() {
            let mock = flow_mock();
            let flow = PkceFlow::new("https://srv.example", mock.clone(), Duration::from_secs(5));
            let (tx, rx) = tokio::sync::oneshot::channel();
            let handle = tokio::spawn(async move {
                flow.start_with(|url| {
                    let _ = tx.send(url.to_string());
                })
                .await
            });
            let _ = rx.await.unwrap();
            let (redirect_uri, _state) = redirect_uri_from_mock(&mock);
            let addr = addr_from_redirect(&redirect_uri);
            let response = send_raw(
                &addr,
                "GET /callback?code=abc HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
            )
            .await;
            assert!(response.starts_with("HTTP/1.1 400"), "{response}");
            let err = handle.await.unwrap().unwrap_err();
            assert!(matches!(err, OwuiError::Auth(_)), "{err:?}");
        }

        #[tokio::test]
        async fn native_session_endpoints_send_no_browser_markers() {
            let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let recorded = Arc::new(StdMutex::new(Vec::<String>::new()));
            let recorded_server = Arc::clone(&recorded);
            let server = tokio::spawn(async move {
                for _ in 0..3 {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let mut buf = Vec::new();
                    let mut chunk = [0_u8; 1024];
                    loop {
                        let n = socket.read(&mut chunk).await.unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                        if let Some(pos) =
                            buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4)
                        {
                            let head = String::from_utf8_lossy(&buf[..pos]).into_owned();
                            let lower = head.to_ascii_lowercase();
                            let content_length = lower
                                .lines()
                                .find_map(|line| line.strip_prefix("content-length:"))
                                .and_then(|v| v.trim().parse::<usize>().ok())
                                .unwrap_or(0);
                            let mut have_body = buf.len().saturating_sub(pos);
                            while have_body < content_length {
                                let n = socket.read(&mut chunk).await.unwrap_or(0);
                                if n == 0 {
                                    break;
                                }
                                buf.extend_from_slice(&chunk[..n]);
                                have_body = buf.len().saturating_sub(pos);
                            }
                            recorded_server.lock().unwrap().push(lower);
                            break;
                        }
                    }
                    let body = json!({
                        "session_id": SESSION_UUID,
                        "token": "access-jwt",
                        "token_type": "Bearer",
                        "expires_at": 1_800_000_000_i64,
                        "refresh_token": "refresh-jwt",
                        "refresh_expires_at": 1_900_000_000_i64
                    })
                    .to_string();
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                         Content-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = socket.write_all(response.as_bytes()).await;
                    let _ = socket.shutdown().await;
                }
            });

            let transport =
                crate::transport::HttpTransport::new(&format!("http://127.0.0.1:{port}")).unwrap();
            let state = valid_state();
            let challenge = s256_challenge(KAT_VERIFIER);
            create_session_request(
                &transport,
                SESSION_REQUEST_NAME,
                "http://127.0.0.1:9/callback",
                &state,
                &challenge,
            )
            .await
            .unwrap();
            exchange_session_code(
                &transport,
                SESSION_UUID,
                "code",
                &generate_code_verifier(),
                "http://127.0.0.1:9/callback",
            )
            .await
            .unwrap();
            refresh_session(&transport, "refresh-jwt").await.unwrap();
            server.await.unwrap();

            let heads = recorded.lock().unwrap();
            assert_eq!(heads.len(), 3);
            for head in heads.iter() {
                for banned in [
                    "\r\norigin:",
                    "\r\nreferer:",
                    "\r\nsec-fetch-",
                    "\r\nx-webui-client:",
                    "\r\ncookie:",
                ] {
                    assert!(!head.contains(banned), "browser marker {banned} in {head}");
                }
                assert!(!head.starts_with("origin:"));
            }
        }
    }
}
