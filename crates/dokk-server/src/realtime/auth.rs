//! Socket.IO CONNECT / `user-join` authentication (rule 2: PKCE session JWTs only).

use std::fmt;

use chrono::Utc;
use serde_json::Value;
use uuid::Uuid;

use crate::auth::sessions_types::sha256_hex;
use crate::auth::tokens;
use crate::realtime::context::RealtimeContext;

/// Verified identity attached to a sid after CONNECT or `user-join`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SocketIdentity {
    pub user_id: Uuid,
    pub name: String,
}

impl SocketIdentity {
    /// `user-join` ack `{id, name}` (vendor `socket/main.py:801-805`).
    #[must_use]
    pub fn ack(&self) -> Value {
        serde_json::json!({ "id": self.user_id.to_string(), "name": self.name })
    }
}

/// Why a socket credential was rejected. Messages stay generic (R9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SocketAuthRejection {
    MissingToken,
    ApiKeyRejected,
    InvalidToken,
    LookupFailed,
}

impl fmt::Display for SocketAuthRejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MissingToken => "authentication required",
            Self::ApiKeyRejected => {
                "API keys are not accepted on socket.io; use a PKCE session token"
            }
            Self::InvalidToken => "invalid or expired session token",
            Self::LookupFailed => "authentication lookup failed",
        })
    }
}

impl std::error::Error for SocketAuthRejection {}

/// CONNECT auth dict `{"token": <jwt>}` (contract `realtime.json` connect.payload).
#[must_use]
pub fn parse_connect_token(auth: Option<&Value>) -> Option<&str> {
    auth?.get("token")?.as_str()
}

/// `user-join` payload `{"auth": {"token": <jwt>}}` (`socket/main.py:801-805`).
#[must_use]
pub fn parse_rotation_token(payload: &Value) -> Option<&str> {
    payload.get("auth")?.get("token")?.as_str()
}

/// Verify a PKCE session access token for `/ws/socket.io`.
///
/// Mirrors the JWT branch of `auth::middleware::authenticate_token` and rejects
/// `sk-` API keys outright (rule 2). Resolves the user so `user-join` can ack
/// `{id, name}` and presence can name the user.
///
/// # Errors
///
/// [`SocketAuthRejection`] — never echoes the token or store detail.
pub async fn verify_socket_token(
    ctx: &RealtimeContext,
    token: &str,
) -> Result<SocketIdentity, SocketAuthRejection> {
    if token.is_empty() {
        return Err(SocketAuthRejection::MissingToken);
    }
    if token.starts_with("sk-") {
        return Err(SocketAuthRejection::ApiKeyRejected);
    }
    let claims = tokens::decode_token(token, &ctx.jwt_secret)
        .map_err(|_| SocketAuthRejection::InvalidToken)?;
    if claims.token_type != "session" {
        return Err(SocketAuthRejection::InvalidToken);
    }
    let sid: Uuid = claims
        .sid
        .parse()
        .map_err(|_| SocketAuthRejection::InvalidToken)?;

    let token_hash = sha256_hex(token);
    let session = ctx
        .sessions
        .get_session_by_token_hash(&token_hash)
        .await
        .map_err(|_| SocketAuthRejection::LookupFailed)?
        .ok_or(SocketAuthRejection::InvalidToken)?;
    if session.id != sid || session.expires_at <= Utc::now() {
        return Err(SocketAuthRejection::InvalidToken);
    }
    let user_id = session.user_id.ok_or(SocketAuthRejection::InvalidToken)?;
    let stamped = session
        .data
        .get("credential_version")
        .and_then(Value::as_i64);
    let current = i64::from(
        ctx.credentials
            .get_version(user_id)
            .await
            .map_err(|_| SocketAuthRejection::LookupFailed)?,
    );
    if stamped != Some(current) {
        return Err(SocketAuthRejection::InvalidToken);
    }
    let user = ctx
        .users
        .get_user(user_id)
        .await
        .map_err(|_| SocketAuthRejection::LookupFailed)?
        .ok_or(SocketAuthRejection::InvalidToken)?;
    Ok(SocketIdentity {
        user_id,
        name: user.name,
    })
}
