//! Request/response types and validation helpers for PKCE sessions.
//! Contract slice: `docs/api/domains/auths.json`.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::ServerError;

// ── Request / response types (contract slice shapes) ────────────────────

/// `POST /api/v1/auths/sessions/requests` request body.
///
/// Contract: `auths.json` paths./api/v1/auths/sessions/requests.post.requestBody.
/// Vendor: `routers/sessions.py:43-71` — `AuthorizationRequest extends SessionForm`.
/// `SessionForm.model_config extra='forbid'` — extra keys are 422.
#[derive(Debug, Deserialize)]
pub struct SessionRequestForm {
    /// Human-readable client name (1–100 chars). Vendor: `sessions.py:45`.
    pub name: String,
    /// Loopback redirect URI (scheme=http, host=127.0.0.1, explicit port).
    /// Vendor validator: `sessions.py:49-71`.
    pub redirect_uri: String,
    /// CSRF nonce (32–256 chars, `[A-Za-z0-9_-]+`). Vendor: `sessions.py:50`.
    pub state: String,
    /// Unpadded base64url SHA-256 of `code_verifier` (EXACTLY 43 chars).
    /// Vendor: `sessions.py:51`.
    pub code_challenge: String,
}

/// `POST /api/v1/auths/sessions/requests` response.
///
/// Contract: `auths.json` responses.200 — exactly `{session_id}`.
#[derive(Debug, Serialize)]
pub struct SessionRequestResponse {
    /// PKCE auth-session id. Vendor: `sessions.py:133`.
    pub session_id: String,
}

/// `POST /api/v1/auths/sessions/exchange` request body.
///
/// Contract: `auths.json` paths./api/v1/auths/sessions/exchange.post.requestBody.
/// Vendor: `routers/sessions.py:74-78` — `ExchangeForm`.
/// NOTE: `ExchangeForm` is a plain `BaseModel` WITHOUT `extra='forbid'` — extras
/// are silently ignored, not 422.
#[derive(Debug, Deserialize)]
pub struct ExchangeForm {
    /// PKCE auth-session id from POST /requests. Vendor: `sessions.py:75`.
    pub session_id: Uuid,
    /// `session_code` JWT from the loopback callback. Vendor: `sessions.py:76`.
    pub code: String,
    /// PKCE code verifier (43–128 chars, `[A-Za-z0-9._~-]+`). Vendor: `sessions.py:77`.
    pub code_verifier: String,
    /// Must byte-equal the value sent to /requests. Vendor: `sessions.py:78`.
    pub redirect_uri: String,
}

/// `POST /api/v1/auths/sessions/refresh` request body.
///
/// Contract: `auths.json` paths./api/v1/auths/sessions/refresh.post.requestBody.
/// Vendor: `routers/sessions.py:81-83` — `RefreshForm` (plain `BaseModel`, NO
/// `extra='forbid'`).
#[derive(Debug, Deserialize)]
pub struct RefreshForm {
    /// The refresh JWT from the last `SessionCredentials`. Vendor: `sessions.py:82`.
    pub refresh_token: String,
    /// Idempotency key (UUID). Vendor: `sessions.py:83`.
    pub request_id: Option<Uuid>,
}

/// `SessionCredentials` returned by /exchange and /refresh.
///
/// Contract: `auths.json` components.schemas.SessionCredentials.
/// Vendor: `utils/sessions.py:54-85` — `credentials()`.
/// EXPIRY: all fields are absolute Unix seconds — NO `expires_in`.
#[derive(Debug, Serialize)]
pub struct SessionCredentialsResponse {
    /// PKCE auth-session id. NOT the completions `session_id` (that is the
    /// socket.io sid). Vendor: `utils/sessions.py:79`.
    pub session_id: String,
    /// Bearer access JWT. Nullable in browser paths; always non-null for
    /// native PKCE. Vendor: `utils/sessions.py:60-64`.
    pub token: String,
    /// Always `"Bearer"`. Vendor: `utils/sessions.py:81`.
    pub token_type: String,
    /// Access-token expiry as absolute Unix SECONDS. Vendor: `:55-56,82`.
    pub expires_at: i64,
    /// Refresh JWT (rotated on every refresh). Vendor: `:65-77,83`.
    pub refresh_token: String,
    /// Session hard deadline as absolute Unix SECONDS. Vendor: `:84`.
    pub refresh_expires_at: i64,
}

/// `POST /api/v1/auths/sessions/{session_id}/authorize` form data from
/// the browser approval page.
#[derive(Debug, Deserialize)]
pub struct AuthorizeForm {
    /// "approve" or "deny". Vendor: `sessions.py:261-305` (approve handler).
    pub action: String,
}

// ── Helpers ──────────────────────────────────────────────────────────────

/// Validate a loopback `redirect_uri` per vendor rules (`sessions.py:49-71`):
/// scheme=http, hostname=127.0.0.1, explicit non-empty port, no
/// username/password/query/fragment. Path component is allowed.
pub fn validate_loopback_redirect(uri: &str) -> Result<(), ServerError> {
    if !uri.starts_with("http://127.0.0.1:") {
        return Err(ServerError::InvalidRequest(
            "redirect_uri must be http://127.0.0.1:<port>".into(),
        ));
    }
    // Explicit non-empty numeric port (vendor parses url.port is not None).
    let after = &uri["http://127.0.0.1:".len()..];
    let port = after.split(['/', '?', '#']).next().unwrap_or("");
    if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ServerError::InvalidRequest(
            "redirect_uri must carry an explicit numeric port".into(),
        ));
    }
    // Reject query and fragment.
    if uri.contains('?') || uri.contains('#') {
        return Err(ServerError::InvalidRequest(
            "redirect_uri must not contain query or fragment".into(),
        ));
    }
    // Reject userinfo (contains @ before host).
    if uri.contains("@127.0.0.1") {
        return Err(ServerError::InvalidRequest(
            "redirect_uri must not contain userinfo".into(),
        ));
    }
    Ok(())
}

/// Validate `code_challenge` is exactly 43 chars of `[A-Za-z0-9_-]+`.
/// Vendor: `sessions.py:51`.
pub fn validate_code_challenge(challenge: &str) -> Result<(), ServerError> {
    if challenge.len() != 43 {
        return Err(ServerError::InvalidRequest(
            "code_challenge must be exactly 43 characters".into(),
        ));
    }
    if !challenge
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(ServerError::InvalidRequest(
            "code_challenge contains invalid characters".into(),
        ));
    }
    Ok(())
}

/// Validate state: 32–256 chars of `[A-Za-z0-9_-]+`.
/// Vendor: `sessions.py:50`.
pub fn validate_state(state: &str) -> Result<(), ServerError> {
    if state.len() < 32 || state.len() > 256 {
        return Err(ServerError::InvalidRequest(
            "state must be between 32 and 256 characters".into(),
        ));
    }
    if !state
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(ServerError::InvalidRequest(
            "state contains invalid characters".into(),
        ));
    }
    Ok(())
}

/// Compute base64url-unpadded SHA-256 (vendor `challenge()` at
/// `sessions.py:86-87`).
#[must_use]
pub fn base64url_nopad_sha256(input: &str) -> String {
    let digest = Sha256::digest(input.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

/// Compute SHA-256 hex digest.
#[must_use]
#[allow(clippy::format_collect)]
pub fn sha256_hex(input: &str) -> String {
    let digest = Sha256::digest(input.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_hex_known_vector() {
        assert_eq!(
            sha256_hex("test"),
            "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
        );
    }

    #[test]
    fn base64url_challenge_rfc7636_appendix_b() {
        // RFC 7636 Appendix B: verifier -> S256 challenge.
        assert_eq!(
            base64url_nopad_sha256("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn loopback_redirect_accepts_valid() {
        assert!(validate_loopback_redirect("http://127.0.0.1:8080/callback").is_ok());
        assert!(validate_loopback_redirect("http://127.0.0.1:1/cb").is_ok());
    }

    #[test]
    fn loopback_redirect_rejects_invalid() {
        for bad in [
            "https://127.0.0.1:8080/cb",     // scheme
            "http://localhost:8080/cb",      // host
            "http://127.0.0.1/cb",           // no port
            "http://127.0.0.1:/cb",          // empty port
            "http://127.0.0.1:abc/cb",       // non-numeric port
            "http://127.0.0.1:8080/cb?x=1",  // query
            "http://127.0.0.1:8080/cb#f",    // fragment
            "http://user@127.0.0.1:8080/cb", // userinfo
        ] {
            assert!(
                validate_loopback_redirect(bad).is_err(),
                "should reject {bad}"
            );
        }
    }

    #[test]
    fn code_challenge_shape() {
        assert!(validate_code_challenge(&"a".repeat(43)).is_ok());
        assert!(validate_code_challenge(&"a".repeat(42)).is_err());
        assert!(validate_code_challenge(&"a".repeat(44)).is_err());
        let mut bad = "a".repeat(42);
        bad.push('+');
        assert!(validate_code_challenge(&bad).is_err());
    }

    #[test]
    fn state_shape() {
        assert!(validate_state(&"s".repeat(32)).is_ok());
        assert!(validate_state(&"s".repeat(256)).is_ok());
        assert!(validate_state(&"s".repeat(31)).is_err());
        assert!(validate_state(&"s".repeat(257)).is_err());
        let mut bad = "s".repeat(31);
        bad.push('!');
        assert!(validate_state(&bad).is_err());
    }
}
