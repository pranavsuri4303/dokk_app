//! Upload payload parsing: the vendor route is multipart/form-data with a
//! `file` part and an optional `metadata` JSON string part (routers/files.py:393-403).
//! axum's `multipart` cargo feature is not enabled, so the two-part form is
//! parsed directly from the raw body bytes; `extract` here also holds the
//! SHA-256 hash + basename helpers the upload flow needs.

use std::fmt::Write as _;

use axum::body::Bytes;
use sha2::{Digest, Sha256};

use crate::error::ServerError;

/// One parsed upload: the required `file` part plus optional `metadata` text.
#[derive(Debug)]
pub struct UploadForm {
    pub filename: String,
    pub content_type: Option<String>,
    pub content: Bytes,
    pub metadata: Option<String>,
}

fn invalid(msg: &str) -> ServerError {
    ServerError::InvalidRequest(msg.to_string())
}

/// SHA-256 hex digest of the raw upload bytes (vendor `_compute_hash`).
#[must_use]
pub fn sha256_hex_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Basename on both `/` and `\` separators (vendor os.path.basename,
/// routers/files.py:461, hardened for Windows-style input); empty → None.
#[must_use]
pub fn basename(raw: &str) -> Option<String> {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw).trim();
    if base.is_empty() || base == "." || base == ".." {
        None
    } else {
        Some(base.to_string())
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn boundary_of(content_type: &str) -> Option<String> {
    let mut parts = content_type.split(';');
    let mime = parts.next()?.trim();
    if !mime.eq_ignore_ascii_case("multipart/form-data") {
        return None;
    }
    for param in parts {
        if let Some((key, value)) = param.split_once('=') {
            if key.trim().eq_ignore_ascii_case("boundary") {
                let boundary = value.trim().trim_matches('"');
                if !boundary.is_empty() {
                    return Some(boundary.to_string());
                }
            }
        }
    }
    None
}

fn disposition_param(disposition: &str, key: &str) -> Option<String> {
    for segment in disposition.split(';').skip(1) {
        let Some((k, v)) = segment.trim().split_once('=') else {
            continue;
        };
        if k.trim().eq_ignore_ascii_case(key) {
            let v = v.trim();
            let unquoted = v
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(v);
            return Some(unquoted.to_string());
        }
    }
    None
}

struct Part<'a> {
    name: Option<String>,
    filename: Option<String>,
    content_type: Option<String>,
    data: &'a [u8],
}

fn parse_headers(raw: &[u8]) -> Result<Vec<(String, String)>, ServerError> {
    let text = std::str::from_utf8(raw).map_err(|_| invalid("malformed multipart headers"))?;
    let mut out = Vec::new();
    for line in text.split("\r\n") {
        if line.trim().is_empty() {
            continue;
        }
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| invalid("malformed multipart headers"))?;
        out.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
    }
    Ok(out)
}

fn iter_parts<'a>(boundary: &str, body: &'a [u8]) -> Result<Vec<Part<'a>>, ServerError> {
    let delim = format!("--{boundary}");
    let sep = format!("\r\n--{boundary}");
    let start = find(body, delim.as_bytes()).ok_or_else(|| invalid("malformed multipart body"))?;
    let mut cursor = start + delim.len();
    let mut parts = Vec::new();
    loop {
        if body[cursor..].starts_with(b"--") {
            break;
        }
        if !body[cursor..].starts_with(b"\r\n") {
            return Err(invalid("malformed multipart boundary"));
        }
        cursor += 2;
        let header_len = find(&body[cursor..], b"\r\n\r\n")
            .ok_or_else(|| invalid("malformed multipart headers"))?;
        let headers = parse_headers(&body[cursor..cursor + header_len])?;
        let data_start = cursor + header_len + 4;
        let data_len = find(&body[data_start..], sep.as_bytes())
            .ok_or_else(|| invalid("unterminated multipart part"))?;
        let data = &body[data_start..data_start + data_len];
        cursor = data_start + data_len + sep.len();

        let mut name = None;
        let mut filename = None;
        let mut content_type = None;
        for (k, v) in headers {
            match k.as_str() {
                "content-disposition" => {
                    name = disposition_param(&v, "name");
                    filename = disposition_param(&v, "filename");
                }
                "content-type" => content_type = Some(v),
                _ => {}
            }
        }
        parts.push(Part {
            name,
            filename,
            content_type,
            data,
        });
    }
    Ok(parts)
}

/// Parse a `multipart/form-data` upload body into the `file` part and optional
/// `metadata` part. Missing `file` → 400; malformed framing → 400.
pub fn parse_multipart(content_type: &str, body: &Bytes) -> Result<UploadForm, ServerError> {
    let boundary = boundary_of(content_type)
        .ok_or_else(|| invalid("multipart/form-data boundary required"))?;
    let mut file: Option<UploadForm> = None;
    let mut metadata: Option<String> = None;
    for part in iter_parts(&boundary, body)? {
        match part.name.as_deref() {
            Some("file") => {
                let filename = part
                    .filename
                    .ok_or_else(|| invalid("file part requires a filename"))?;
                file = Some(UploadForm {
                    filename,
                    content_type: part.content_type,
                    content: Bytes::copy_from_slice(part.data),
                    metadata: None,
                });
            }
            Some("metadata") => {
                let text = std::str::from_utf8(part.data)
                    .map_err(|_| invalid("Invalid metadata format"))?;
                metadata = Some(text.to_string());
            }
            _ => {}
        }
    }
    let mut form = file.ok_or_else(|| invalid("file is required"))?;
    form.metadata = metadata;
    Ok(form)
}

/// Parse the optional `metadata` part: a JSON object string (vendor
/// routers/files.py:449-457; non-JSON → 400 "Invalid metadata format").
pub fn parse_metadata(raw: Option<&str>) -> Result<serde_json::Value, ServerError> {
    match raw {
        None => Ok(serde_json::json!({})),
        Some(text) => {
            let value: serde_json::Value =
                serde_json::from_str(text).map_err(|_| invalid("Invalid metadata format"))?;
            if value.is_object() {
                Ok(value)
            } else {
                Err(invalid("Invalid metadata format"))
            }
        }
    }
}

/// Extraction outcome: `Ok(Some(text))` indexable text, `Ok(None)` nothing to
/// index (binary/empty), `Err(msg)` a failed extraction.
pub type ExtractResult = Result<Option<String>, String>;

/// Seam for richer extractors (PDF/OCR) to swap in later.
pub trait TextExtractor: Send + Sync {
    fn extract(&self, filename: &str, content_type: Option<&str>, bytes: &[u8]) -> ExtractResult;
}

/// Deterministic extractor: plain text and markdown (plus other text payloads)
/// decoded verbatim; binary types yield no text (PDF/OCR deferred).
pub struct PlainTextExtractor;

const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "md", "markdown", "mdx", "rst", "csv", "tsv", "json", "jsonl", "jsonc", "yaml", "yml",
    "toml", "xml", "html", "htm", "log", "ini", "cfg", "conf", "ipynb",
];
const TEXT_APPLICATION_TYPES: &[&str] = &[
    "application/json",
    "application/xml",
    "application/javascript",
    "application/x-javascript",
    "application/x-yaml",
    "application/yaml",
    "application/x-toml",
    "application/x-sh",
];

fn extension_of(filename: &str) -> String {
    filename
        .rsplit_once('.')
        .map_or_else(String::new, |(_, ext)| ext.to_ascii_lowercase())
}

fn base_media_type(content_type: Option<&str>) -> String {
    content_type
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

fn is_textual(filename: &str, content_type: Option<&str>) -> bool {
    let media = base_media_type(content_type);
    if media.starts_with("text/") || TEXT_APPLICATION_TYPES.contains(&media.as_str()) {
        return true;
    }
    if TEXT_EXTENSIONS.contains(&extension_of(filename).as_str()) {
        return true;
    }
    // Unknown/generic payloads are sniffed by content (vendor `_is_text_file`).
    media.is_empty() || media == "application/octet-stream"
}

fn decode_text(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || bytes.contains(&0) {
        return None;
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        // Latin-1 fallback mirrors vendor `_is_text_file` for legacy encodings.
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text).to_string();
    (!text.trim().is_empty()).then_some(text)
}

impl TextExtractor for PlainTextExtractor {
    fn extract(&self, filename: &str, content_type: Option<&str>, bytes: &[u8]) -> ExtractResult {
        if !is_textual(filename, content_type) {
            return Ok(None);
        }
        Ok(decode_text(bytes))
    }
}

/// Extract indexable text with the default deterministic extractor.
pub fn extract_text(filename: &str, content_type: Option<&str>, bytes: &[u8]) -> ExtractResult {
    PlainTextExtractor.extract(filename, content_type, bytes)
}

#[cfg(test)]
mod tests;
