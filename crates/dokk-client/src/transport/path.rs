//! Path encoding and validation utilities.

use crate::error::DokkClientError;

/// Percent-encode a URL path segment (RFC 3986). Space → `%20`, never `+`.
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

/// Validate a canonical hyphenated UUID (8-4-4-4-12 hex).
///
/// Chat-domain convenience — other domains may carry non-UUID ids
/// (e.g. knowledge external ids shaped `ext:<conn>:<store>`).
/// Use [`encode_path_segment`] for generic path safety.
///
/// # Errors
///
/// [`DokkClientError::InvalidInput`] when `input` is not a canonical UUID.
pub fn validate_uuid(input: &str) -> Result<(), DokkClientError> {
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
        Err(DokkClientError::InvalidInput(format!(
            "`{input}` is not a canonical UUID"
        )))
    }
}
