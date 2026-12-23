//! `DokkError` — the flat error enum surfaced to Swift, plus the conversion
//! from `dokk-owui` errors.

use dokk_owui::OwuiError;

/// Errors surfaced to Swift. Flat enum per the `UniFFI` contract; the original
/// `OwuiError` detail is logged via `tracing` before conversion.
#[derive(uniffi::Error, Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DokkError {
    /// The controller has no valid server URL/credential, or a completion
    /// was attempted without a PKCE session.
    #[error("dokk is not configured (missing server URL/credential, or PKCE session required — run dokk login)")]
    NotConfigured,
    /// The credential was rejected (HTTP 401/403) or the auth flow failed.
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
}

impl From<OwuiError> for DokkError {
    fn from(err: OwuiError) -> Self {
        match err {
            OwuiError::NotConfigured(msg) => {
                tracing::warn!(%msg, "owui not configured");
                Self::NotConfigured
            }
            OwuiError::Auth(msg) => {
                tracing::warn!(%msg, "owui auth error");
                Self::Auth
            }
            OwuiError::Network(msg) => {
                tracing::warn!(%msg, "owui network error");
                Self::Network
            }
            OwuiError::Http { status, .. } => {
                // Never log response body snippets from the FFI boundary.
                tracing::warn!(status, "owui http error");
                if status == 401 || status == 403 {
                    Self::Auth
                } else {
                    Self::Server { status }
                }
            }
            OwuiError::Decode(msg) => {
                tracing::warn!(%msg, "owui decode error");
                Self::Decode
            }
            OwuiError::HistoryCycle(id) => {
                tracing::warn!(%id, "corrupt chat DAG from server");
                Self::Decode
            }
            OwuiError::InvalidInput(msg) => {
                tracing::warn!(%msg, "owui invalid input");
                Self::Decode
            }
            OwuiError::NotImplemented(hint) => Self::Unimplemented { hint },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owui_error_mapping() {
        assert_eq!(
            DokkError::from(OwuiError::Http {
                status: 401,
                body_snippet: String::new()
            }),
            DokkError::Auth
        );
        assert_eq!(
            DokkError::from(OwuiError::Http {
                status: 503,
                body_snippet: "down".into()
            }),
            DokkError::Server { status: 503 }
        );
        assert_eq!(
            DokkError::from(OwuiError::NotImplemented("x".into())),
            DokkError::Unimplemented { hint: "x".into() }
        );
        assert_eq!(
            DokkError::from(OwuiError::HistoryCycle("m".into())),
            DokkError::Decode
        );
        assert_eq!(
            DokkError::from(OwuiError::InvalidInput("bad".into())),
            DokkError::Decode
        );
        let not_configured = DokkError::from(OwuiError::NotConfigured(
            "PKCE session required — run dokk login".into(),
        ));
        assert_eq!(not_configured, DokkError::NotConfigured);
        assert!(not_configured
            .to_string()
            .contains("PKCE session required — run dokk login"));
    }
}
