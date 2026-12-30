//! Auth-route guard for [`super::transport::MockTransport`].
//!
//! Rule 2 (docs/agents/_playbook.md): `sk-...` API keys must never be presented to
//! socket.io or native-session endpoints. This module enforces that
//! invariant on every mock request.

use crate::auth::AuthSource;
use crate::error::DokkClientError;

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

/// Rule-2 guard: `sk-...` API keys must never be presented to socket.io or
/// the native-session endpoints (REST-only credential).
pub(crate) fn guard_auth_route(path: &str, auth: &AuthKind) -> Result<(), DokkClientError> {
    let session_or_socket_only =
        path.starts_with("/ws/socket.io") || path.starts_with("/api/v1/auths/sessions/");
    if *auth == AuthKind::ApiKey && session_or_socket_only {
        return Err(DokkClientError::Auth(format!(
            "rule 2 violation: API key presented to session/socket-only endpoint `{path}`"
        )));
    }
    Ok(())
}
