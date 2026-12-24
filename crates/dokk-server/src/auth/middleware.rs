//! Request authentication: `Authorization: Bearer <JWT>` session tokens or
//! `sk-` API keys. Browser flows use the `dokk_session` cookie (same JWT).

use axum::extract::FromRequestParts;
use axum::http::header::{AUTHORIZATION, COOKIE};
use axum::http::request::Parts;
use axum::http::HeaderMap;
use chrono::Utc;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::sessions_types::sha256_hex;
use crate::auth::tokens;
use crate::error::ServerError;

/// Name of the browser session cookie set at signin/signup.
pub const SESSION_COOKIE: &str = "dokk_session";

/// Authenticated principal extracted from a request.
#[derive(Debug, Clone)]
pub struct AuthUser {
    /// Owning user id.
    pub user_id: Uuid,
    /// PKCE/browser session id when authenticated via JWT; `None` for API keys.
    pub session_id: Option<Uuid>,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ServerError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| ServerError::Unauthorized("authentication required".into()))?;
        let token = header
            .strip_prefix("Bearer ")
            .ok_or_else(|| ServerError::Unauthorized("authentication required".into()))?;
        authenticate_token(state, token).await
    }
}

/// Validate a bearer token (session JWT or `sk-` API key) and resolve the user.
pub(crate) async fn authenticate_token(
    state: &AppState,
    token: &str,
) -> Result<AuthUser, ServerError> {
    if token.starts_with("sk-") {
        let key_hash = sha256_hex(token);
        let key = state
            .stores
            .api_keys
            .get_key_by_hash(&key_hash)
            .await?
            .ok_or_else(|| ServerError::Unauthorized("Invalid API key.".into()))?;
        let _ = state.stores.api_keys.touch_key(key.id).await;
        return Ok(AuthUser {
            user_id: key.user_id,
            session_id: None,
        });
    }

    let claims = tokens::decode_token(token, &state.jwt_secret)
        .map_err(|_| ServerError::Unauthorized("Invalid or expired token.".into()))?;
    if claims.token_type != "session" {
        return Err(ServerError::Unauthorized(
            "Invalid or expired token.".into(),
        ));
    }
    let sid: Uuid = claims
        .sid
        .parse()
        .map_err(|_| ServerError::Unauthorized("Invalid or expired token.".into()))?;

    let token_hash = sha256_hex(token);
    let session = state
        .stores
        .sessions
        .get_session_by_token_hash(&token_hash)
        .await?
        .ok_or_else(|| ServerError::Unauthorized("Invalid or expired token.".into()))?;
    if session.id != sid || session.expires_at <= Utc::now() {
        return Err(ServerError::Unauthorized(
            "Invalid or expired token.".into(),
        ));
    }
    let user_id = session
        .user_id
        .ok_or_else(|| ServerError::Unauthorized("Invalid or expired token.".into()))?;

    // Credential-version stamp invalidates sessions on password change
    // (Dokk analog of vendor `session_stamp`, utils/auth.py:742,785).
    let stamped = session
        .data
        .get("credential_version")
        .and_then(serde_json::Value::as_i64);
    let current = i64::from(state.stores.credentials.get_version(user_id).await?);
    if stamped != Some(current) {
        return Err(ServerError::Unauthorized(
            "Session invalidated. Sign in again.".into(),
        ));
    }

    Ok(AuthUser {
        user_id,
        session_id: Some(sid),
    })
}

/// Read the `dokk_session` cookie value from request headers.
pub(crate) fn cookie_token(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let mut kv = part.trim().splitn(2, '=');
        if kv.next() == Some(SESSION_COOKIE) {
            return kv.next().map(str::to_string);
        }
    }
    None
}

/// Authenticate a browser request via its session cookie.
pub(crate) async fn authenticate_cookie(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<AuthUser, ServerError> {
    let token = cookie_token(headers).ok_or_else(|| {
        ServerError::Unauthorized("Browser session required. Sign in first.".into())
    })?;
    authenticate_token(state, &token).await
}
