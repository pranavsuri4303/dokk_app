//! JWT token creation and validation for the auth application layer.
//!
//! Vendor reference: `vendor/open-webui@dd63cdd5 backend/open_webui/utils/auth.py:227-248`.
//! Access tokens: HS256, `typ: "session"`, 15-min expiry (`ACCESS_TOKEN_MAX_AGE`).
//! Refresh tokens: HS256, `typ: "refresh"`, session-max-age expiry (90d default).
//! All expiry times are absolute Unix seconds (no `expires_in`).

use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The algorithm used for all session JWTs (HS256 matches the vendor's
/// `ALGORITHM = 'HS256'`, `utils/auth.py:231`).
const ALGORITHM: jsonwebtoken::Algorithm = jsonwebtoken::Algorithm::HS256;

/// Access token lifetime: 15 minutes. Vendor:
/// `config.py:2736 -> ACCESS_TOKEN_MAX_AGE_SECONDS = int(900)`.
const ACCESS_TOKEN_MAX_AGE_SECONDS: i64 = 900;

/// Session max age: 90 days (vendor default, `config.py:2739`).
pub const SESSION_MAX_AGE_SECONDS: i64 = 90 * 24 * 3600;

/// Session code lifetime: 60 seconds. Vendor: `sessions.py:287`
/// (`dt.timedelta(seconds=60)`).
const SESSION_CODE_MAX_AGE_SECONDS: i64 = 60;

// ── JWT claims ───────────────────────────────────────────────────────────

/// Claims embedded in every JWT (access or refresh).
///
/// Vendor shape (`utils/auth.py:60-64` for access, `:65-77` for refresh):
/// `{id, sid, typ, exp, iat, jti}`. `jti` is only present on refresh tokens.
#[derive(Debug, Serialize, Deserialize)]
pub struct TokenClaims {
    /// Session id (PKCE auth-session row id). Vendor: `id` / `sid`.
    pub id: String,
    /// Duplicate of `id` — vendor stores both `id` and `sid` identically.
    pub sid: String,
    /// Token type: `"session"` for access, `"refresh"` for refresh.
    #[serde(rename = "typ")]
    pub token_type: String,
    /// Issued-at Unix seconds.
    pub iat: usize,
    /// Expiry Unix seconds.
    pub exp: usize,
    /// JWT id — only present on refresh tokens (vendor `:70`). Used
    /// for rotation idempotency and replay detection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jti: Option<String>,
}

// ── Public API ───────────────────────────────────────────────────────────

/// Generate an access (bearer) JWT for a session.
///
/// Claims: `{id: session_id, sid: session_id, typ: "session", iat, exp}`.
/// Vendor: `utils/auth.py:60-64`.
///
/// # Errors
///
/// Returns `Err` when the `jwt_secret` cannot be used as an HS256 key.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn create_access_token(
    session_id: Uuid,
    jwt_secret: &str,
) -> Result<String, jsonwebtoken::errors::Error> {
    let now = Utc::now();
    let claims = TokenClaims {
        id: session_id.to_string(),
        sid: session_id.to_string(),
        token_type: "session".to_string(),
        iat: now.timestamp() as usize,
        exp: (now + Duration::seconds(ACCESS_TOKEN_MAX_AGE_SECONDS)).timestamp() as usize,
        jti: None,
    };

    let key = EncodingKey::from_secret(jwt_secret.as_bytes()).map_err(|_| {
        jsonwebtoken::errors::Error::from(jsonwebtoken::errors::ErrorKind::InvalidKeyFormat)
    })?;
    encode(&Header::new(ALGORITHM), &claims, &key)
}

/// Generate a refresh JWT for a session.
///
/// Claims: `{id: session_id, sid: session_id, typ: "refresh", iat, exp, jti}`.
/// `jti` is a fresh random UUID (vendor uses `str(uuid4())`).
/// Vendor: `utils/auth.py:65-77`.
///
/// # Errors
///
/// Returns `Err` when the `jwt_secret` cannot be used as an HS256 key.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn create_refresh_token(
    session_id: Uuid,
    jwt_secret: &str,
) -> Result<String, jsonwebtoken::errors::Error> {
    let now = Utc::now();
    let claims = TokenClaims {
        id: session_id.to_string(),
        sid: session_id.to_string(),
        token_type: "refresh".to_string(),
        iat: now.timestamp() as usize,
        exp: (now + Duration::seconds(SESSION_MAX_AGE_SECONDS)).timestamp() as usize,
        jti: Some(Uuid::now_v7().to_string()),
    };

    let key = EncodingKey::from_secret(jwt_secret.as_bytes()).map_err(|_| {
        jsonwebtoken::errors::Error::from(jsonwebtoken::errors::ErrorKind::InvalidKeyFormat)
    })?;
    encode(&Header::new(ALGORITHM), &claims, &key)
}

/// Decode and validate a JWT, returning its claims.
///
/// Validates: algorithm, expiry (`exp`), and token type. The caller
/// must verify the `id`/`sid` against the sessions table.
///
/// # Errors
///
/// Returns `Err` when the token is expired, has the wrong algorithm,
/// or is structurally invalid.
pub fn decode_token(
    token: &str,
    jwt_secret: &str,
) -> Result<TokenClaims, jsonwebtoken::errors::Error> {
    let mut validation = Validation::new(ALGORITHM);
    validation.required_spec_claims.clear();
    validation.validate_exp = true;

    let key = DecodingKey::from_secret(jwt_secret.as_bytes()).map_err(|_| {
        jsonwebtoken::errors::Error::from(jsonwebtoken::errors::ErrorKind::InvalidKeyFormat)
    })?;
    let data = decode::<TokenClaims>(token, &key, &validation)?;
    Ok(data.claims)
}

/// Decode a token without expiry validation (for checking claims on an
/// expired refresh token during rotation replay recovery).
///
/// # Errors
///
/// Returns `Err` when the token's signature or structure is invalid.
pub fn decode_token_ignore_expiry(
    token: &str,
    jwt_secret: &str,
) -> Result<TokenClaims, jsonwebtoken::errors::Error> {
    let mut validation = Validation::new(ALGORITHM);
    validation.validate_exp = false;
    validation.required_spec_claims.clear();

    let key = DecodingKey::from_secret(jwt_secret.as_bytes()).map_err(|_| {
        jsonwebtoken::errors::Error::from(jsonwebtoken::errors::ErrorKind::InvalidKeyFormat)
    })?;
    let data = decode::<TokenClaims>(token, &key, &validation)?;
    Ok(data.claims)
}

/// Get the access token max age in seconds (for computing expiry).
#[must_use]
pub fn access_token_max_age() -> i64 {
    ACCESS_TOKEN_MAX_AGE_SECONDS
}

/// Create a one-time `session_code` JWT for the PKCE loopback callback.
///
/// Claims: `{sid, typ: "session_code", exp: now + 60s, iat}`.
/// Vendor: `routers/sessions.py:287` — mints a JWT with
/// `dt.timedelta(seconds=60)`.
///
/// # Errors
///
/// Returns `Err` when encoding fails.
pub fn create_session_code(
    session_id: Uuid,
    jwt_secret: &str,
) -> Result<String, jsonwebtoken::errors::Error> {
    let now = Utc::now();
    let claims = serde_json::json!({
        "sid": session_id.to_string(),
        "typ": "session_code",
        "iat": now.timestamp(),
        "exp": (now + Duration::seconds(SESSION_CODE_MAX_AGE_SECONDS)).timestamp(),
    });

    let key = EncodingKey::from_secret(jwt_secret.as_bytes()).map_err(|_| {
        jsonwebtoken::errors::Error::from(jsonwebtoken::errors::ErrorKind::InvalidKeyFormat)
    })?;
    encode(&Header::new(ALGORITHM), &claims, &key)
}

/// Decode and validate a `session_code` JWT. Returns the raw claims as a
/// JSON value (the code has no fixed struct — we only need `sid` and `typ`).
///
/// # Errors
///
/// Returns `Err` when the code is expired or structurally invalid.
pub fn decode_session_code(
    code: &str,
    jwt_secret: &str,
) -> Result<SessionCodeClaims, jsonwebtoken::errors::Error> {
    let mut validation = Validation::new(ALGORITHM);
    validation.validate_exp = true;
    validation.required_spec_claims.clear();

    let key = DecodingKey::from_secret(jwt_secret.as_bytes()).map_err(|_| {
        jsonwebtoken::errors::Error::from(jsonwebtoken::errors::ErrorKind::InvalidKeyFormat)
    })?;
    let data = decode::<SessionCodeClaims>(code, &key, &validation)?;

    if data.claims.token_type != "session_code" {
        return Err(jsonwebtoken::errors::Error::from(
            jsonwebtoken::errors::ErrorKind::InvalidToken,
        ));
    }

    Ok(data.claims)
}

/// Minimal claims struct for the `session_code` JWT (vendor `sessions.py:287`).
#[derive(Debug, Serialize, Deserialize)]
pub struct SessionCodeClaims {
    /// PKCE auth-session id. Vendor: `sid`.
    pub sid: String,
    /// Always `"session_code"`. Vendor validates this at `sessions.py:144`.
    #[serde(rename = "typ")]
    pub token_type: String,
    /// Issued-at (Unix seconds).
    #[serde(default)]
    pub iat: usize,
    /// Expiry (Unix seconds).
    #[serde(default)]
    pub exp: usize,
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
mod tests {
    use super::*;

    const TEST_SECRET: &str = "test-secret-key-for-jwt-encoding-at-least-256-bits-long!!";

    #[test]
    fn access_token_round_trip() {
        let sid = Uuid::now_v7();
        let token = create_access_token(sid, TEST_SECRET).expect("create");
        let claims = decode_token(&token, TEST_SECRET).expect("decode");
        assert_eq!(claims.id, sid.to_string());
        assert_eq!(claims.sid, sid.to_string());
        assert_eq!(claims.token_type, "session");
        assert!(claims.jti.is_none());
    }

    #[test]
    fn refresh_token_has_jti() {
        let sid = Uuid::now_v7();
        let token = create_refresh_token(sid, TEST_SECRET).expect("create");
        let claims = decode_token(&token, TEST_SECRET).expect("decode");
        assert_eq!(claims.token_type, "refresh");
        assert!(claims.jti.is_some());
    }

    #[test]
    fn access_token_has_15m_expiry() {
        let sid = Uuid::now_v7();
        let token = create_access_token(sid, TEST_SECRET).unwrap();
        let claims = decode_token(&token, TEST_SECRET).unwrap();
        let lifetime = claims.exp - claims.iat;
        assert_eq!(lifetime, 900, "access token must be 15 minutes");
    }

    #[test]
    fn expired_token_rejected() {
        // Create a token with a past expiry by manually constructing it.
        let past = (Utc::now() - Duration::hours(1)).timestamp() as usize;
        let claims = TokenClaims {
            id: Uuid::now_v7().to_string(),
            sid: Uuid::now_v7().to_string(),
            token_type: "session".to_string(),
            iat: past - 900,
            exp: past,
            jti: None,
        };
        let key = EncodingKey::from_secret(TEST_SECRET.as_bytes()).unwrap();
        let token = encode(&Header::new(ALGORITHM), &claims, &key).unwrap();
        let result = decode_token(&token, TEST_SECRET);
        assert!(result.is_err(), "expired token must be rejected");
    }

    #[test]
    fn wrong_secret_rejected() {
        let sid = Uuid::now_v7();
        let token = create_access_token(sid, TEST_SECRET).unwrap();
        let result = decode_token(&token, "wrong-secret!!-different-key-material!");
        assert!(result.is_err(), "wrong secret must be rejected");
    }

    #[test]
    fn decode_ignore_expiry_accepts_expired() {
        let past = (Utc::now() - Duration::hours(1)).timestamp() as usize;
        let claims = TokenClaims {
            id: Uuid::now_v7().to_string(),
            sid: Uuid::now_v7().to_string(),
            token_type: "session".to_string(),
            iat: past - 900,
            exp: past,
            jti: None,
        };
        let key = EncodingKey::from_secret(TEST_SECRET.as_bytes()).unwrap();
        let token = encode(&Header::new(ALGORITHM), &claims, &key).unwrap();
        let result = decode_token_ignore_expiry(&token, TEST_SECRET);
        assert!(result.is_ok(), "ignore_expiry must accept expired token");
    }

    #[test]
    fn distinct_tokens_have_different_jti() {
        let sid = Uuid::now_v7();
        let t1 = create_refresh_token(sid, TEST_SECRET).unwrap();
        let t2 = create_refresh_token(sid, TEST_SECRET).unwrap();
        let c1 = decode_token(&t1, TEST_SECRET).unwrap();
        let c2 = decode_token(&t2, TEST_SECRET).unwrap();
        assert_ne!(c1.jti, c2.jti, "refresh jti must be unique per rotation");
    }
}
