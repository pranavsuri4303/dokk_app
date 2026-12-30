//! Error types for the `dokk-client` SDK.

/// Maximum number of body bytes retained in [`DokkClientError::Http`] snippets.
pub const BODY_SNIPPET_BYTES: usize = 512;

/// Secret-bearing JSON field names whose values must never appear in a snippet.
const SECRET_JSON_KEYS: &[&str] = &[
    "token",
    "access_token",
    "refresh_token",
    "code_verifier",
    "id_token",
    "api_key",
];

/// Scrub token-shaped material from a response body excerpt.
///
/// Removes:
/// - `sk-...` API keys (`sk-***`)
/// - `Bearer <token>` fragments (`Bearer ***`)
/// - JSON string values for `token`, `access_token`, `refresh_token`,
///   `code_verifier`, `id_token`, and `api_key` (`"<redacted>"`)
#[must_use]
pub fn scrub_secrets(input: &str) -> String {
    let scrubbed = scrub_secret_json_fields(input);
    let scrubbed = scrub_bearer_tokens(&scrubbed);
    scrub_sk_tokens(&scrubbed)
}

/// Build a truncated, scrubbed, printable excerpt of a response body.
#[must_use]
pub fn body_snippet(body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    let scrubbed = scrub_secrets(&text);
    if scrubbed.len() <= BODY_SNIPPET_BYTES {
        scrubbed
    } else {
        // Truncate on a char boundary to stay valid UTF-8.
        let mut end = BODY_SNIPPET_BYTES;
        while !scrubbed.is_char_boundary(end) {
            end -= 1;
        }
        let mut out = String::from(&scrubbed[..end]);
        out.push('…');
        out
    }
}

fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'+' | b'/' | b'=')
}

/// Replace `sk-...` keys with `sk-***`.
fn scrub_sk_tokens(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        let boundary_before = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
        if boundary_before && bytes[i..].starts_with(b"sk-") {
            let mut end = i + 3;
            while end < bytes.len()
                && (bytes[end].is_ascii_alphanumeric() || matches!(bytes[end], b'-' | b'_' | b'.'))
            {
                end += 1;
            }
            out.push_str("sk-***");
            i = end;
        } else {
            let ch = input[i..].chars().next().unwrap_or('\u{fffd}');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Replace `Bearer <token>` fragments (case-insensitive) with `Bearer ***`.
fn scrub_bearer_tokens(input: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        let matches_bearer = i + 6 <= bytes.len()
            && lower.as_bytes()[i..i + 6] == *b"bearer"
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
            && (i + 6 == bytes.len() || !bytes[i + 6].is_ascii_alphanumeric());
        if matches_bearer {
            out.push_str(&input[i..i + 6]);
            let mut end = i + 6;
            while end < bytes.len() && bytes[end] == b' ' {
                out.push(' ');
                end += 1;
            }
            if end < bytes.len() && is_token_char(bytes[end]) {
                while end < bytes.len() && is_token_char(bytes[end]) {
                    end += 1;
                }
                out.push_str("***");
            }
            i = end;
        } else {
            let ch = input[i..].chars().next().unwrap_or('\u{fffd}');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn is_secret_key(key: &str) -> bool {
    SECRET_JSON_KEYS.contains(&key)
}

/// Find the index just past the closing quote of a JSON string starting at
/// `start` (which points at the opening quote). Returns `None` if unterminated.
fn json_string_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return Some(i + 1),
            _ => i += 1,
        }
    }
    None
}

/// Replace string values of secret-bearing JSON keys with `"\***"` (no quotes
/// around the stars) while leaving the rest of the payload intact.
fn scrub_secret_json_fields(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'"' {
            let ch = input[i..].chars().next().unwrap_or('\u{fffd}');
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        let Some(key_end) = json_string_end(bytes, i) else {
            out.push_str(&input[i..]);
            break;
        };
        let raw_key = &input[i + 1..key_end - 1];
        // Skip whitespace after the key to find a colon (JSON object member).
        let mut after_key = key_end;
        while after_key < bytes.len() && bytes[after_key].is_ascii_whitespace() {
            after_key += 1;
        }
        if after_key < bytes.len() && bytes[after_key] == b':' && is_secret_key(raw_key) {
            let mut cursor = after_key + 1;
            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            // Copy key + colon + whitespace verbatim, then redact the value.
            out.push_str(&input[i..cursor]);
            if cursor < bytes.len() && bytes[cursor] == b'"' {
                if let Some(value_end) = json_string_end(bytes, cursor) {
                    out.push_str("\"<redacted>\"");
                    i = value_end;
                    continue;
                }
            }
            // Non-string (or malformed) value: redact the scalar token.
            while cursor < bytes.len()
                && !matches!(bytes[cursor], b',' | b'}' | b']' | b'\n' | b'\r')
            {
                cursor += 1;
            }
            out.push_str("<redacted>");
            i = cursor;
        } else {
            out.push_str(&input[i..key_end]);
            i = key_end;
        }
    }
    out
}

/// Any failure surfaced by `dokk-client`.
#[derive(Debug, thiserror::Error)]
pub enum DokkClientError {
    /// Non-2xx HTTP response. `body_snippet` is a truncated, scrubbed excerpt
    /// of the response body (token-shaped material is redacted).
    #[error("server returned HTTP {status}: {body_snippet}")]
    Http {
        /// HTTP status code of the failed response.
        status: u16,
        /// Truncated, scrubbed response body excerpt.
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
    /// The client is missing required configuration (server URL, credentials,
    /// or a PKCE session where one is required).
    #[error("not configured: {0}")]
    NotConfigured(String),
    /// Caller supplied an invalid request value (for example a non-UUID id).
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// The chat history DAG contains a `parentId` cycle. Flatten refuses to
    /// loop forever and reports the repeated node instead.
    #[error("chat history contains a parentId cycle at message {0}")]
    HistoryCycle(String),
    /// A capability that is intentionally not implemented yet (e.g. the
    /// socket.io realtime client, which lands in Milestone 1).
    #[error("not implemented: {0}")]
    NotImplemented(String),
}

impl DokkClientError {
    /// Build [`DokkClientError::Http`] from a status code and raw body bytes,
    /// truncating and scrubbing the body to [`BODY_SNIPPET_BYTES`].
    #[must_use]
    pub fn http(status: u16, body: &[u8]) -> Self {
        Self::Http {
            status,
            body_snippet: body_snippet(body),
        }
    }
}

impl From<serde_json::Error> for DokkClientError {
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
        let err = DokkClientError::http(500, &body);
        match err {
            DokkClientError::Http {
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

    #[test]
    fn scrub_removes_sk_keys() {
        let out = scrub_secrets(r#"{"detail":"bad key sk-test-secret123"}"#);
        assert!(!out.contains("test-secret123"), "{out}");
        assert!(out.contains("sk-***"), "{out}");
    }

    #[test]
    fn scrub_removes_bearer_fragments() {
        let out = scrub_secrets("Authorization: Bearer abc.def.ghi-123");
        assert!(!out.contains("abc.def.ghi-123"), "{out}");
        assert!(out.contains("Bearer ***"), "{out}");
        let lower = scrub_secrets("authorization: bearer tok_123");
        assert!(!lower.contains("tok_123"), "{lower}");
    }

    #[test]
    fn scrub_removes_json_secret_fields() {
        let input = r#"{
            "token": "tok_secret",
            "access_token": "access_secret",
            "refresh_token": "refresh_secret",
            "code_verifier": "verifier_secret",
            "other": "keep_me"
        }"#;
        let out = scrub_secrets(input);
        for secret in [
            "tok_secret",
            "access_secret",
            "refresh_secret",
            "verifier_secret",
        ] {
            assert!(!out.contains(secret), "leaked {secret} in {out}");
        }
        assert!(out.contains("keep_me"), "{out}");
        assert!(out.contains("\"<redacted>\""), "{out}");
    }

    #[test]
    fn scrub_handles_compact_json_and_escaped_quotes() {
        let input = r#"{"access_token":"a\"b-secret","n":1}"#;
        let out = scrub_secrets(input);
        assert!(!out.contains("a\\\"b-secret"), "{out}");
        assert!(!out.contains("a\"b-secret"), "{out}");
        assert!(out.contains(",\"n\":1}"), "{out}");
    }

    #[test]
    fn body_snippet_scrubs_before_truncating() {
        let body = format!(
            "{{\"access_token\":\"{}\",\"detail\":\"x\"}}",
            "a".repeat(BODY_SNIPPET_BYTES * 2)
        );
        let snippet = body_snippet(body.as_bytes());
        assert!(!snippet.contains("aaaa"), "{snippet}");
        assert!(snippet.contains("<redacted>"), "{snippet}");
    }

    #[test]
    fn non_secret_fields_survive_scrubbing() {
        let input = r#"{"token_type":"Bearer","detail":"Not authenticated"}"#;
        let out = scrub_secrets(input);
        assert!(out.contains("Not authenticated"), "{out}");
    }
}
