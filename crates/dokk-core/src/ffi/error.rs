//! `DokkError` — the flat error enum surfaced to Swift, the conversion from
//! `dokk-client` errors, and the vendor-verified error-mapping rules.
//!
//! ## Mapping rule (binding; vendor-verified at `dd63cdd5`, v0.14.3)
//!
//! The generic [`From<DokkClientError>`] conversion is deliberately coarse: 401/403
//! map to [`DokkError::Auth`], other non-2xx to [`DokkError::Server`].
//! Route-specific refinement (`NotFound`, `Permission`, `Conflict`) is done by
//! the owning domain lane, keyed on the vendor `detail` literal **and** the
//! route — never on the HTTP status alone, because `Open WebUI` reuses the same
//! literals for different meanings on different routes. The pre-declared
//! variants below document exactly which (route, status, detail) combinations
//! map where; the literals are exported as `DETAIL_*` constants so lanes never
//! retype them. Per-route wire tests land with the domain lanes (R4).
//!
//! Session re-auth triggers (Lane 1.4's refresh loop): the `UNAUTHORIZED`
//! literal or the bare `'Invalid token'` session-path detail — see
//! [`classify_auth_detail`]. Everything unmatched must surface as a generic
//! error, never be silently bucketed into `Auth` or `NotFound`.

use dokk_client::DokkClientError;

/// Vendor `ERROR_MESSAGES.UNAUTHORIZED` (`constants.py:70`). A session-path
/// 401 with this detail means the access token was rejected → re-auth.
pub const DETAIL_UNAUTHORIZED: &str = "401 Unauthorized";

/// Vendor `ERROR_MESSAGES.ACCESS_PROHIBITED` (`constants.py:71-73`).
/// **Ambiguous by design**: raised both by route-level permission/ownership
/// handlers and by the unverified-user auth layer
/// (`utils/auth.py:620-627`, `get_verified_user`). Never map it blind — see
/// [`DokkError::Permission`].
pub const DETAIL_ACCESS_PROHIBITED: &str =
    "You do not have permission to access this resource. Please contact your administrator for assistance.";

/// Vendor `ERROR_MESSAGES.NOT_FOUND` (`constants.py:79`). On
/// `GET /api/v1/chats/{id}` a 401 with this detail means the chat is missing
/// or inaccessible (`routers/chats.py:1645`) → [`DokkError::NotFound`].
pub const DETAIL_NOT_FOUND: &str = "We could not find what you're looking for :/";

/// Vendor `ERROR_MESSAGES.INVALID_TOKEN` (`constants.py:59`). Raised on the
/// **API-key** path (`utils/auth.py:570`) and the machine-tunnel path
/// (`utils/auth.py:435`) — it is *not* a PKCE-session re-auth trigger. On
/// `GET /api/v1/chats/share/{share_id}` it means no user was resolved
/// (`routers/chats.py:1407-1410`); see [`DokkError::Auth`].
pub const DETAIL_INVALID_TOKEN: &str =
    "Your session has expired or the token is invalid. Please sign in again.";

/// Vendor `ERROR_MESSAGES.DEFAULT()` with no argument (`constants.py:41`
/// assigns `_error_message`; the no-arg return is `constants.py:16-18`).
/// Means [`DokkError::NotFound`] **only** on `GET /chats/{id}/pinned`
/// (`routers/chats.py:2040`) and `POST /chats/{id}/pin`
/// (`routers/chats.py:2061`). The same literal on clone/archive/folder/tags
/// routes (`routers/chats.py:2256, 2372, 2570, 2591, 2663`) is **not**
/// `NotFound` — surface it generically there.
pub const DETAIL_DEFAULT: &str = "Something went wrong :/";

/// The bare session-path detail (`utils/auth.py:496-499`, also `:487`):
/// the PKCE access token resolved no user → session validity check, then
/// re-auth. Distinct from the [`DETAIL_INVALID_TOKEN`] constant, which is the
/// API-key/tunnel path.
pub const DETAIL_INVALID_TOKEN_SESSION: &str = "Invalid token";

/// Missing-bearer detail (`utils/auth.py:458`): a client-side credential
/// problem, not a server session expiry → client error, not re-auth.
pub const DETAIL_NOT_AUTHENTICATED: &str = "Not authenticated";

/// How the FFI layer must react to a 401 `detail` literal.
///
/// Rust-side helper for domain lanes and the Lane 1.4 refresh loop; it does
/// not cross the `UniFFI` boundary (Swift sees only [`DokkError`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthReaction {
    /// The session credential was rejected: run a session-validity check and
    /// re-authenticate if the session is dead (Lane 1.4 owns the refresh
    /// loop). Triggered by [`DETAIL_UNAUTHORIZED`] or
    /// [`DETAIL_INVALID_TOKEN_SESSION`] only.
    Reauth,
    /// Client-side credential problem (e.g. no bearer sent) — fix the
    /// request/configuration; do not burn a refresh attempt.
    ClientError,
    /// The detail is not a recognized auth-layer literal. Surface a generic
    /// error; never silently bucket it (it may be a route-level
    /// permission/missing-resource signal — apply the route-scoped rules on
    /// [`DokkError`] instead).
    Unmatched,
}

/// Classify a vendor 401 `detail` for the session re-auth decision.
///
/// Vendor ground truth (`dd63cdd5`): re-auth triggers are `UNAUTHORIZED`
/// (`constants.py:70`) and the literal `'Invalid token'` on the session path
/// (`utils/auth.py:496-499`). The `INVALID_TOKEN` *constant*
/// (`constants.py:59`) is the API-key path (`utils/auth.py:570`) and tunnel
/// (`:435`), so it is deliberately [`AuthReaction::Unmatched`] here.
/// `'Not authenticated'` (`utils/auth.py:458`) is a client error.
#[must_use]
pub fn classify_auth_detail(detail: &str) -> AuthReaction {
    match detail {
        DETAIL_UNAUTHORIZED | DETAIL_INVALID_TOKEN_SESSION => AuthReaction::Reauth,
        DETAIL_NOT_AUTHENTICATED => AuthReaction::ClientError,
        _ => AuthReaction::Unmatched,
    }
}

/// Errors surfaced to Swift. Flat enum per the `UniFFI` contract; the original
/// `DokkClientError` detail is logged via `tracing` before conversion.
#[derive(uniffi::Error, Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DokkError {
    /// The controller has no valid server URL/credential, or a completion
    /// was attempted without a PKCE session.
    #[error("dokk is not configured (missing server URL/credential, or PKCE session required — run dokk login)")]
    NotConfigured,
    /// The credential was rejected (HTTP 401/403) or the auth flow failed.
    ///
    /// Route-scoped notes (vendor `dd63cdd5`):
    /// - Re-auth triggers are [`DETAIL_UNAUTHORIZED`] and
    ///   [`DETAIL_INVALID_TOKEN_SESSION`] — see [`classify_auth_detail`].
    /// - `GET /chats/share/{share_id}` 401 carries
    ///   [`DETAIL_ACCESS_PROHIBITED`] when a user was resolved but lacks
    ///   access, and [`DETAIL_INVALID_TOKEN`] when no user was resolved
    ///   (`routers/chats.py:1407-1410`). `get_optional_verified_user`
    ///   (`routers/chats.py:142-150`) swallows auth exceptions, so a **dead
    ///   PKCE session surfaces as `INVALID_TOKEN` there**: with a session
    ///   held, run a validity check and re-auth if dead; anonymous callers
    ///   get sign-in/unavailable, not a refresh attempt.
    #[error("authentication failed")]
    Auth,
    /// Transport-level failure.
    #[error("network failure")]
    Network,
    /// Server answered with a non-success HTTP status.
    #[error("server error (HTTP {status})")]
    Server {
        /// HTTP status code.
        status: u16,
    },
    /// A response did not match the versioned contract.
    #[error("failed to decode a server response")]
    Decode,
    /// A capability the Rust core has not implemented yet (e.g. realtime
    /// socket.io streaming, which lands in M1/M2). Carries a hint.
    #[error("not implemented: {hint}")]
    Unimplemented {
        /// What is missing and when it lands.
        hint: String,
    },
    /// The addressed resource does not exist (or is not visible to this user).
    ///
    /// Map **only** these vendor-verified combinations (`dd63cdd5`):
    /// - `GET /api/v1/chats/{id}`: 401 + [`DETAIL_NOT_FOUND`]
    ///   (`routers/chats.py:1645`).
    /// - `GET /api/v1/chats/{id}/pinned`: 401 + [`DETAIL_DEFAULT`]
    ///   (`routers/chats.py:2040`).
    /// - `POST /api/v1/chats/{id}/pin`: 401 + [`DETAIL_DEFAULT`]
    ///   (`routers/chats.py:2061`).
    ///
    /// The [`DETAIL_DEFAULT`] literal on any other route (clone/archive/folder/
    /// tags: `routers/chats.py:2256, 2372, 2570, 2591, 2663`) is **not**
    /// `NotFound`. Never map from status alone.
    #[error("not found")]
    NotFound,
    /// The request conflicts with existing server state (e.g. duplicate
    /// registration: vendor `ID_TAKEN` / `MODEL_ID_TAKEN` / `NAME_TAG_TAKEN`,
    /// `constants.py:54-56`). Reserved for owning lanes to map explicitly per
    /// route — never inferred from a status code alone.
    #[error("conflict with existing server state")]
    Conflict,
    /// The user is authenticated but not allowed to perform this operation.
    ///
    /// Map 401/403 + [`DETAIL_ACCESS_PROHIBITED`] **only after** a
    /// session-validity check, and only where the raising handler is a
    /// permission/ownership check. On `POST /api/v1/chats/{id}`
    /// (`routers/chats.py:1663, 1673`) and `DELETE /api/v1/chats/{id}`
    /// (`routers/chats.py:1991-1994`) the same literal is **ambiguous**: the
    /// unverified-user auth layer raises it too (`utils/auth.py:620-627`,
    /// `get_verified_user`), so a dead session can masquerade as a permission
    /// denial. Verify the session first; never map blind.
    #[error("permission denied")]
    Permission,
}

impl From<DokkClientError> for DokkError {
    fn from(err: DokkClientError) -> Self {
        match err {
            DokkClientError::NotConfigured(msg) => {
                tracing::warn!(%msg, "client not configured");
                Self::NotConfigured
            }
            DokkClientError::Auth(msg) => {
                tracing::warn!(%msg, "client auth error");
                Self::Auth
            }
            DokkClientError::Network(msg) => {
                tracing::warn!(%msg, "client network error");
                Self::Network
            }
            DokkClientError::Http { status, .. } => {
                // Never log response body snippets from the FFI boundary.
                // Coarse on purpose: route-scoped NotFound/Permission/Conflict
                // refinement belongs to the domain lanes (see module docs).
                tracing::warn!(status, "client http error");
                if status == 401 || status == 403 {
                    Self::Auth
                } else {
                    Self::Server { status }
                }
            }
            DokkClientError::Decode(msg) => {
                tracing::warn!(%msg, "client decode error");
                Self::Decode
            }
            DokkClientError::HistoryCycle(id) => {
                tracing::warn!(%id, "corrupt chat DAG from server");
                Self::Decode
            }
            DokkClientError::InvalidInput(msg) => {
                tracing::warn!(%msg, "client invalid input");
                Self::Decode
            }
            DokkClientError::NotImplemented(hint) => Self::Unimplemented { hint },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_error_mapping() {
        assert_eq!(
            DokkError::from(DokkClientError::Http {
                status: 401,
                body_snippet: String::new()
            }),
            DokkError::Auth
        );
        assert_eq!(
            DokkError::from(DokkClientError::Http {
                status: 503,
                body_snippet: "down".into()
            }),
            DokkError::Server { status: 503 }
        );
        assert_eq!(
            DokkError::from(DokkClientError::NotImplemented("x".into())),
            DokkError::Unimplemented { hint: "x".into() }
        );
        assert_eq!(
            DokkError::from(DokkClientError::HistoryCycle("m".into())),
            DokkError::Decode
        );
        assert_eq!(
            DokkError::from(DokkClientError::InvalidInput("bad".into())),
            DokkError::Decode
        );
        let not_configured = DokkError::from(DokkClientError::NotConfigured(
            "PKCE session required — run dokk login".into(),
        ));
        assert_eq!(not_configured, DokkError::NotConfigured);
        assert!(not_configured
            .to_string()
            .contains("PKCE session required — run dokk login"));
    }

    #[test]
    fn session_reauth_triggers_are_exactly_the_vendor_session_literals() {
        // constants.py:70 and utils/auth.py:496-499 — the only re-auth triggers.
        assert_eq!(
            classify_auth_detail(DETAIL_UNAUTHORIZED),
            AuthReaction::Reauth
        );
        assert_eq!(
            classify_auth_detail(DETAIL_INVALID_TOKEN_SESSION),
            AuthReaction::Reauth
        );
    }

    #[test]
    fn not_authenticated_is_a_client_error_not_reauth() {
        // utils/auth.py:458 — missing bearer, not a dead session.
        assert_eq!(
            classify_auth_detail(DETAIL_NOT_AUTHENTICATED),
            AuthReaction::ClientError
        );
    }

    #[test]
    fn api_key_invalid_token_constant_is_not_a_session_reauth_trigger() {
        // constants.py:59 raised at utils/auth.py:570 (API key) / :435
        // (tunnel): must NOT burn a PKCE refresh attempt.
        assert_eq!(
            classify_auth_detail(DETAIL_INVALID_TOKEN),
            AuthReaction::Unmatched
        );
    }

    #[test]
    fn ambiguous_and_route_scoped_literals_are_never_bucketed_blind() {
        // ACCESS_PROHIBITED: permission handler vs unverified-user auth layer
        // (utils/auth.py:620-627) — needs a session-validity check first.
        assert_eq!(
            classify_auth_detail(DETAIL_ACCESS_PROHIBITED),
            AuthReaction::Unmatched
        );
        // NOT_FOUND / DEFAULT() are route-scoped resource signals, not auth.
        assert_eq!(
            classify_auth_detail(DETAIL_NOT_FOUND),
            AuthReaction::Unmatched
        );
        assert_eq!(
            classify_auth_detail(DETAIL_DEFAULT),
            AuthReaction::Unmatched
        );
        // Anything unrecognized surfaces generically.
        assert_eq!(
            classify_auth_detail("some future vendor detail"),
            AuthReaction::Unmatched
        );
    }

    #[test]
    fn predeclared_variants_have_stable_display() {
        assert_eq!(DokkError::NotFound.to_string(), "not found");
        assert_eq!(
            DokkError::Conflict.to_string(),
            "conflict with existing server state"
        );
        assert_eq!(DokkError::Permission.to_string(), "permission denied");
    }
}
