//! Path encoding and validation utilities.

use crate::error::OwuiError;

/// Percent-encode a single URL path segment (RFC 3986 unreserved characters
/// stay literal; everything else is `%XX` uppercase). A space becomes `%20`,
/// never `+` — query escaping must not be used for path segments.
#[must_use]
pub fn encode_path_segment(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push(char::from(HEX[usize::from(b >> 4)]));
            out.push(char::from(HEX[usize::from(b & 0x0f)]));
        }
    }
    out
}

/// Validate that `input` is a canonical hyphenated UUID (8-4-4-4-12 hex).
///
/// **Chats-domain convenience, not a universal rule.** Chat ids are
/// canonical UUIDs, so `chats` validates before interpolation; other
/// domains must NOT assume UUID ids (e.g. knowledge carries virtual
/// external ids shaped `ext:<conn>:<store>`, vendor
/// `retrieval/external.py:482-488`). The generic path-safety tool is
/// [`encode_path_segment`], which accepts any segment.
///
/// # Errors
///
/// [`OwuiError::InvalidInput`] when `input` is not a canonical UUID.
pub fn validate_uuid(input: &str) -> Result<(), OwuiError> {
    let valid = input.len() == 36
        && input.as_bytes().iter().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                *b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        });
    if valid {
        Ok(())
    } else {
        Err(OwuiError::InvalidInput(format!(
            "`{input}` is not a canonical UUID"
        )))
    }
}
