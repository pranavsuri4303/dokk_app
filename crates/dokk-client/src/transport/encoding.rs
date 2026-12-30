//! Body encoding and multipart serialisation (platform-neutral).
//!
//! Everything here is pure Rust — no native-only deps. WASM `fetch`
//! implementors render the same wire bytes.

use crate::error::DokkClientError;

use super::types::{EncodedBody, MultipartPart, TransportBody};

impl TransportBody {
    /// Render the body to wire bytes + content type, or `None` for
    /// [`TransportBody::Empty`].
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Decode`] if a JSON body cannot be serialized;
    /// [`DokkClientError::InvalidInput`] if a content type contains CR/LF
    /// (header injection).
    pub fn encode(&self) -> Result<Option<EncodedBody>, DokkClientError> {
        match self {
            Self::Empty => Ok(None),
            Self::Json(value) => Ok(Some(EncodedBody {
                content_type: "application/json".to_string(),
                bytes: serde_json::to_vec(value)?,
            })),
            Self::Bytes {
                content_type,
                bytes,
            } => {
                if content_type.contains(['\r', '\n']) {
                    return Err(DokkClientError::InvalidInput(
                        "content type must not contain CR/LF".into(),
                    ));
                }
                Ok(Some(EncodedBody {
                    content_type: content_type.clone(),
                    bytes: bytes.clone(),
                }))
            }
            Self::Multipart { parts } => Ok(Some(encode_multipart(parts)?)),
        }
    }
}

/// Escape a `Content-Disposition` parameter value (quotes/backslashes and
/// CR/LF never reach the wire raw).
fn escape_header_param(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Deterministic multipart boundary derived from the part **shapes** (name,
/// filename, payload length) via sha2 — already a crate dependency, so no
/// RNG is needed and tests can pin the exact bytes. Payload bytes are
/// deliberately not hashed: the salt loop below already guarantees the
/// boundary cannot collide with any part content (RFC 2046), and hashing
/// full payloads would re-read every upload byte for no additional safety.
pub(crate) fn multipart_boundary(parts: &[MultipartPart]) -> String {
    use sha2::{Digest as _, Sha256};
    use std::fmt::Write as _;

    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part.name.as_bytes());
        hasher.update([0]);
        hasher.update(part.filename.as_deref().unwrap_or_default().as_bytes());
        hasher.update([0]);
        hasher.update(part.bytes.len().to_le_bytes());
        hasher.update([0xff]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(32);
    for byte in digest.iter().take(16) {
        let _ = write!(&mut hex, "{byte:02x}");
    }
    let mut boundary = format!("dokk-{hex}");
    let mut salt = 0_u32;
    while parts.iter().any(|part| {
        part.bytes
            .windows(boundary.len())
            .any(|window| window == boundary.as_bytes())
    }) {
        salt += 1;
        boundary = format!("dokk-{hex}-{salt}");
    }
    boundary
}

/// Render `multipart/form-data` bytes (RFC 7578) without native-only deps.
///
/// # Errors
///
/// [`DokkClientError::InvalidInput`] when a per-part content type contains CR/LF
/// (same rule as [`TransportBody::Bytes`]: a crafted value could terminate
/// the part headers and forge additional parts).
fn encode_multipart(parts: &[MultipartPart]) -> Result<EncodedBody, DokkClientError> {
    use std::fmt::Write as _;
    use std::io::Write as _;

    for part in parts {
        if part
            .content_type
            .as_deref()
            .is_some_and(|ct| ct.contains(['\r', '\n']))
        {
            return Err(DokkClientError::InvalidInput(
                "part content type must not contain CR/LF".into(),
            ));
        }
    }
    let boundary = multipart_boundary(parts);
    let mut out = Vec::new();
    for part in parts {
        let _ = write!(out, "--{boundary}\r\n");
        let mut disposition = format!(
            "Content-Disposition: form-data; name=\"{}\"",
            escape_header_param(&part.name)
        );
        if let Some(filename) = &part.filename {
            let _ = write!(
                disposition,
                "; filename=\"{}\"",
                escape_header_param(filename)
            );
        }
        let _ = write!(out, "{disposition}\r\n");
        if let Some(content_type) = &part.content_type {
            let _ = write!(out, "Content-Type: {content_type}\r\n");
        }
        out.extend_from_slice(b"\r\n");
        out.extend_from_slice(&part.bytes);
        out.extend_from_slice(b"\r\n");
    }
    let _ = write!(out, "--{boundary}--\r\n");
    Ok(EncodedBody {
        content_type: format!("multipart/form-data; boundary={boundary}"),
        bytes: out,
    })
}
