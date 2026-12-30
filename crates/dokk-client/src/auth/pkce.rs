use base64::Engine as _;
use sha2::Digest as _;
use sha2::Sha256;

#[cfg(not(target_arch = "wasm32"))]
use rand::RngExt as _;
#[cfg(not(target_arch = "wasm32"))]
use std::fmt::Write as _;

use crate::transport::encode_path_segment;

use super::types::{CODE_CHALLENGE_LEN, STATE_MAX_LEN, STATE_MIN_LEN};

const VERIFIER_CHARSET: &[u8] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
/// Lower bound of a valid `code_verifier` length.
pub const VERIFIER_MIN_LEN: usize = 43;
/// Upper bound of a valid `code_verifier` length.
pub const VERIFIER_MAX_LEN: usize = 128;

/// Random 96-char code verifier. Native-only (cfg-gated for WASM).
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn generate_code_verifier() -> String {
    generate_code_verifier_of(96)
}

/// Random code verifier of `len` chars (clamped 43..=128). Native-only.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn generate_code_verifier_of(len: usize) -> String {
    let len = len.clamp(VERIFIER_MIN_LEN, VERIFIER_MAX_LEN);
    let mut rng = rand::rng();
    (0..len)
        .map(|_| VERIFIER_CHARSET[rng.random_range(0..VERIFIER_CHARSET.len())] as char)
        .collect()
}

/// RFC 7636 charset/length check.
#[must_use]
pub fn is_valid_code_verifier(verifier: &str) -> bool {
    (VERIFIER_MIN_LEN..=VERIFIER_MAX_LEN).contains(&verifier.len())
        && verifier
            .as_bytes()
            .iter()
            .all(|b| VERIFIER_CHARSET.contains(b))
}

/// S256 challenge: base64url, no padding, SHA-256 of verifier bytes (always 43 chars).
#[must_use]
pub fn s256_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}

/// URL-safe base64 (no padding) of `len` random bytes. Native-only.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn random_state(len: usize) -> String {
    let mut rng = rand::rng();
    let bytes: Vec<u8> = (0..len).map(|_| rng.random()).collect();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Random canonical UUID v4. Native-only.
#[cfg(not(target_arch = "wasm32"))]
#[must_use]
pub fn random_uuid_v4() -> String {
    let mut rng = rand::rng();
    let mut bytes = [0_u8; 16];
    rng.fill(&mut bytes);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = |slice: &[u8]| -> String {
        let mut out = String::with_capacity(slice.len() * 2);
        for byte in slice {
            let _ = write!(&mut out, "{byte:02x}");
        }
        out
    };
    format!(
        "{}-{}-{}-{}-{}",
        hex(&bytes[0..4]),
        hex(&bytes[4..6]),
        hex(&bytes[6..8]),
        hex(&bytes[8..10]),
        hex(&bytes[10..16])
    )
}

/// Browser approval URL: `{base}/auth/sessions/{session_id}` (plural).
#[must_use]
pub fn session_approve_url(server_base: &str, session_id: &str) -> String {
    let base = server_base.trim_end_matches('/');
    format!("{base}/auth/sessions/{}", encode_path_segment(session_id))
}

/// Percent-encode a string for use in a query component (minimal, no deps).
#[must_use]
pub fn form_urlencoded_escape(input: &str) -> String {
    url::form_urlencoded::byte_serialize(input.as_bytes()).collect()
}

/// Parse `?a=b&c=d` (with percent-decoding) out of a request target.
#[must_use]
pub fn parse_query_pairs(request_target: &str) -> Vec<(String, String)> {
    let Some((_, query)) = request_target.split_once('?') else {
        return Vec::new();
    };
    url::form_urlencoded::parse(query.as_bytes())
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

pub(crate) fn is_state_charset_valid(state: &str) -> bool {
    (STATE_MIN_LEN..=STATE_MAX_LEN).contains(&state.len())
        && state
            .as_bytes()
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

pub(crate) fn is_challenge_charset_valid(challenge: &str) -> bool {
    challenge.len() == CODE_CHALLENGE_LEN
        && challenge
            .as_bytes()
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// Extract the `request-target` from the first line of an HTTP request.
#[must_use]
pub fn request_target(head: &str) -> Option<&str> {
    head.split_whitespace().nth(1)
}
