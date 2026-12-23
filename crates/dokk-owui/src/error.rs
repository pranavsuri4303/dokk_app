//! Error types for the `Open WebUI` client core.

/// Maximum number of body bytes retained in [`OwuiError::Http`] snippets.
pub const BODY_SNIPPET_BYTES: usize = 512;

/// Build a truncated, printable excerpt of a response body.
#[must_use]
pub fn body_snippet(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    if text.len() <= BODY_SNIPPET_BYTES {
        text.into_owned()
    } else {
        // Truncate on a char boundary to stay valid UTF-8.
        let mut end = BODY_SNIPPET_BYTES;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let mut out = String::from(&text[..end]);
        out.push('…');
        out
    }
}

/// Any failure surfaced by `dokk-owui`.
#[derive(Debug, thiserror::Error)]
pub enum OwuiError {
    /// Non-2xx HTTP response. `body_snippet` is a truncated, best-effort
    /// excerpt of the response body (never a full secret dump).
    #[error("server returned HTTP {status}: {body_snippet}")]
    Http {
        /// HTTP status code of the failed response.
        status: u16,
        /// Truncated response body excerpt.
        body_snippet: String,
    },
    /// Transport-level failure (DNS, TLS, connection refused, timeouts).
    #[error("network error: {0}")]
    Network(String),
    /// JSON (de)serialization failure against the documented contract.
    #[error("decode error: {0}")]
    Decode(String),
    /// Authentication/authorization failure, including PKCE flow problems.
    #[error("auth error: {0}")]
    Auth(String),
    /// The client is missing required configuration (server URL, credentials).
    #[error("not configured: {0}")]
    NotConfigured(String),
    /// The chat history DAG contains a `parentId` cycle. Flatten refuses to
    /// loop forever and reports the repeated node instead.
    #[error("chat history contains a parentId cycle at message {0}")]
    HistoryCycle(String),
    /// A capability that is intentionally not implemented yet (e.g. the
    /// socket.io realtime client, which lands in Milestone 1).
    #[error("not implemented: {0}")]
    NotImplemented(String),
}

impl OwuiError {
    /// Build [`OwuiError::Http`] from a status code and raw body bytes,
    /// truncating the body to [`BODY_SNIPPET_BYTES`] for the snippet.
    #[must_use]
    pub fn http(status: u16, body: &[u8]) -> Self {
        Self::Http {
            status,
            body_snippet: body_snippet(body),
        }
    }
}

impl From<serde_json::Error> for OwuiError {
    fn from(err: serde_json::Error) -> Self {
        Self::Decode(err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_snippet_truncates_long_bodies() {
        let body = vec![b'x'; BODY_SNIPPET_BYTES + 10];
        let err = OwuiError::http(500, &body);
        match err {
            OwuiError::Http {
                status,
                body_snippet: snippet,
            } => {
                assert_eq!(status, 500);
                assert!(
                    snippet.len() <= BODY_SNIPPET_BYTES + 4,
                    "snippet must be truncated"
                );
                assert!(snippet.ends_with('…'));
            }
            other => panic!("unexpected variant: {other:?}"),
        }
    }
}
