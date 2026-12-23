//! Platform-neutral transport layer.
//!
//! All `Open WebUI` REST traffic crosses this async trait so the core stays
//! WASM-ready: macOS/iOS ship [`HttpTransport`] (reqwest + rustls), tests ship
//! [`crate::mock::MockTransport`], and a WASM build can drop in a
//! `fetch`-based implementor without touching this crate's API surface.
//!
//! Contract note (rule 2 of CLAUDE.md): the transport carries an
//! [`crate::auth::AuthSource`] per request. `sk-...` API keys authenticate
//! REST **only**; they must never be presented to `/ws/socket.io`. The
//! realtime layer takes [`crate::auth::SessionTokens`] at the type level.
//!
//! Native clients must not look like browsers: `Open WebUI` rejects session
//! calls carrying `Origin`, `Referer`, `Sec-Fetch-*`, `X-WebUI-Client`, or
//! cookies. [`HttpTransport`] never sets any of those headers and uses a
//! cookie-free reqwest client.

#![allow(clippy::module_name_repetitions)] // `Transport*` names are the contract vocabulary

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;
use serde::de::DeserializeOwned;

use crate::auth::AuthSource;
#[cfg(not(target_arch = "wasm32"))]
use crate::error::body_snippet;
use crate::error::OwuiError;

/// A boxed, unbounded byte stream used for streaming (SSE) responses.
pub type ByteStream = futures::stream::BoxStream<'static, Result<Vec<u8>, OwuiError>>;

/// HTTP verbs used by the `Open WebUI` REST surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HttpMethod {
    /// `GET`
    Get,
    /// `POST`
    Post,
    /// `PUT`
    Put,
    /// `PATCH`
    Patch,
    /// `DELETE`
    Delete,
}

impl fmt::Display for HttpMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        };
        f.write_str(name)
    }
}

/// One part of a `multipart/form-data` body (vendor upload flows: files,
/// audio transcriptions, ... — audit §1 "Uploads / binary").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultipartPart {
    /// Form field name (e.g. `file`, `metadata`).
    pub name: String,
    /// Optional filename; marks the part as a file upload.
    pub filename: Option<String>,
    /// Optional per-part content type.
    pub content_type: Option<String>,
    /// Part payload bytes.
    pub bytes: Vec<u8>,
}

/// Request body variants carried across the transport seam.
///
/// The seam stays platform-neutral: [`TransportBody::encode`] renders any
/// variant to `(content_type, bytes)` without native-only dependencies, so
/// a WASM `fetch` implementor can send the same bodies.
#[derive(Debug, Clone, PartialEq)]
pub enum TransportBody {
    /// No body.
    Empty,
    /// JSON body, sent as `application/json`.
    Json(serde_json::Value),
    /// Raw bytes with an explicit content type (binary flows).
    Bytes {
        /// MIME type of `bytes`.
        content_type: String,
        /// Payload bytes.
        bytes: Vec<u8>,
    },
    /// `multipart/form-data` parts.
    Multipart {
        /// Parts in wire order.
        parts: Vec<MultipartPart>,
    },
}

/// A body rendered to wire bytes plus its `Content-Type` header value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedBody {
    /// Value for the `Content-Type` header.
    pub content_type: String,
    /// Serialized payload.
    pub bytes: Vec<u8>,
}

impl TransportBody {
    /// Convenience constructor for a JSON body.
    #[must_use]
    pub fn json(value: serde_json::Value) -> Self {
        Self::Json(value)
    }

    /// Whether this body carries no payload.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    /// The JSON payload, when this is a [`TransportBody::Json`] body.
    #[must_use]
    pub fn json_value(&self) -> Option<&serde_json::Value> {
        match self {
            Self::Json(value) => Some(value),
            _ => None,
        }
    }

    /// Render the body to wire bytes + content type, or `None` for
    /// [`TransportBody::Empty`].
    ///
    /// # Errors
    ///
    /// [`OwuiError::Decode`] if a JSON body cannot be serialized;
    /// [`OwuiError::InvalidInput`] if a content type contains CR/LF
    /// (header injection).
    pub fn encode(&self) -> Result<Option<EncodedBody>, OwuiError> {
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
                    return Err(OwuiError::InvalidInput(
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
fn multipart_boundary(parts: &[MultipartPart]) -> String {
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
/// [`OwuiError::InvalidInput`] when a per-part content type contains CR/LF
/// (same rule as [`TransportBody::Bytes`]: a crafted value could terminate
/// the part headers and forge additional parts).
fn encode_multipart(parts: &[MultipartPart]) -> Result<EncodedBody, OwuiError> {
    use std::fmt::Write as _;
    use std::io::Write as _;

    for part in parts {
        if part
            .content_type
            .as_deref()
            .is_some_and(|ct| ct.contains(['\r', '\n']))
        {
            return Err(OwuiError::InvalidInput(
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

/// A single transport-level request.
#[derive(Debug, Clone)]
pub struct TransportRequest {
    /// HTTP verb.
    pub method: HttpMethod,
    /// URL path beginning with `/`, e.g. `/api/v1/models`. It is joined onto
    /// the transport's base URL. Prefer putting query parameters in
    /// [`TransportRequest::query`]; a query already embedded here is
    /// preserved by [`TransportRequest::full_path`].
    pub path: String,
    /// Query parameters, form-urlencoded in insertion order by
    /// [`TransportRequest::full_path`].
    pub query: Vec<(String, String)>,
    /// Extra request headers. Native transports reject browser markers
    /// (`Origin`, `Referer`, `Sec-Fetch-*`, `X-WebUI-Client`, `Cookie`) and
    /// CR/LF injection — `Open WebUI` native-client detection (rule 2).
    pub headers: Vec<(String, String)>,
    /// Request body.
    pub body: TransportBody,
    /// Credential carried by this request.
    pub auth: AuthSource,
}

impl TransportRequest {
    /// Constructor for a body-less request with any verb.
    #[must_use]
    pub fn new(method: HttpMethod, path: impl Into<String>, auth: AuthSource) -> Self {
        Self {
            method,
            path: path.into(),
            query: Vec::new(),
            headers: Vec::new(),
            body: TransportBody::Empty,
            auth,
        }
    }

    /// Convenience constructor for a body-less `GET`.
    #[must_use]
    pub fn get(path: impl Into<String>, auth: AuthSource) -> Self {
        Self::new(HttpMethod::Get, path, auth)
    }

    /// Convenience constructor for a JSON `POST`.
    #[must_use]
    pub fn post(path: impl Into<String>, auth: AuthSource, body: serde_json::Value) -> Self {
        Self::new(HttpMethod::Post, path, auth).with_body(TransportBody::Json(body))
    }

    /// Append a query parameter (builder style).
    #[must_use]
    pub fn with_query(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.query.push((key.into(), value.into()));
        self
    }

    /// Append an extra header (builder style).
    #[must_use]
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// Replace the body (builder style).
    #[must_use]
    pub fn with_body(mut self, body: TransportBody) -> Self {
        self.body = body;
        self
    }

    /// The path with the query string appended (`?k=v&...`,
    /// form-urlencoded, insertion order). This is the request target the
    /// transports send and the mock records.
    #[must_use]
    pub fn full_path(&self) -> String {
        if self.query.is_empty() {
            return self.path.clone();
        }
        let mut serializer = url::form_urlencoded::Serializer::new(String::new());
        for (key, value) in &self.query {
            serializer.append_pair(key, value);
        }
        let separator = if self.path.contains('?') { '&' } else { '?' };
        format!("{}{separator}{}", self.path, serializer.finish())
    }
}

/// A fully-buffered transport response.
#[derive(Debug, Clone)]
pub struct TransportResponse {
    /// HTTP status code.
    pub status: u16,
    /// Complete response body bytes.
    pub body: Vec<u8>,
}

impl TransportResponse {
    /// Whether the status is 2xx.
    #[must_use]
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// Deserialize the body from JSON into `T`, mapping failures to
    /// [`OwuiError::Decode`].
    ///
    /// # Errors
    ///
    /// [`OwuiError::Decode`] when the body is not valid JSON for `T`.
    pub fn json<T: DeserializeOwned>(&self) -> Result<T, OwuiError> {
        serde_json::from_slice(&self.body).map_err(OwuiError::from)
    }

    /// The body decoded as UTF-8 (lossy).
    #[must_use]
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// The single networking seam of this crate.
///
/// Implementations must be cheap to share across tasks (`Send + Sync`).
#[async_trait]
pub trait Transport: Send + Sync {
    /// Perform a fully-buffered request. Implementations map non-2xx statuses
    /// to [`OwuiError::Http`] with a truncated, scrubbed body snippet.
    ///
    /// # Errors
    ///
    /// Proposes [`OwuiError::Http`] for non-2xx responses, [`OwuiError::Network`]
    /// for transport failures, [`OwuiError::NotConfigured`] for invalid URLs.
    async fn request(&self, req: TransportRequest) -> Result<TransportResponse, OwuiError>;

    /// Perform a request whose body arrives as a byte stream (SSE).
    ///
    /// The default implementation buffers [`Transport::request`] and yields
    /// one chunk, which keeps mock/embedded transports working; the HTTP
    /// transport overrides this with true incremental streaming.
    ///
    /// # Errors
    ///
    /// Same mapping as [`Transport::request`]. Non-2xx responses are consumed
    /// fully and reported as [`OwuiError::Http`] before any stream is returned.
    async fn stream(&self, req: TransportRequest) -> Result<ByteStream, OwuiError> {
        let resp = self.request(req).await?;
        Ok(Box::pin(futures::stream::iter([Ok(resp.body)])))
    }
}

/// Helper: check success and return the body, mapping non-2xx to
/// [`OwuiError::Http`].
///
/// # Errors
///
/// Returns [`OwuiError::Http`] for non-2xx statuses.
pub fn ensure_success(resp: TransportResponse) -> Result<TransportResponse, OwuiError> {
    if resp.is_success() {
        Ok(resp)
    } else {
        Err(OwuiError::http(resp.status, &resp.body))
    }
}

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

// ---------------------------------------------------------------------------
// reqwest-backed transport (native platforms only; WASM gets a fetch impl later)
// ---------------------------------------------------------------------------

/// Connection/request timeouts for [`HttpTransport`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HttpTimeouts {
    /// TCP/TLS connect timeout. Default: 10 seconds.
    pub connect: Duration,
    /// Whole-response timeout for buffered requests (and response headers for
    /// streaming requests). Default: 30 seconds.
    pub request: Duration,
    /// Maximum idle gap between streamed body chunks. Default: 120 seconds.
    pub stream_idle: Duration,
}

impl Default for HttpTimeouts {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(10),
            request: Duration::from_secs(30),
            stream_idle: Duration::from_secs(120),
        }
    }
}

/// [`Transport`] backed by `reqwest` with rustls TLS (never native-tls).
#[cfg(not(target_arch = "wasm32"))]
pub struct HttpTransport {
    /// Base URL without a trailing slash; a non-empty path prefix (reverse
    /// proxy setups) is preserved because we concatenate, never `Url::join`
    /// (which would drop the base path on absolute-path joins).
    base: String,
    client: reqwest::Client,
    timeouts: HttpTimeouts,
}

#[cfg(not(target_arch = "wasm32"))]
impl HttpTransport {
    /// Create a transport for `base_url`, e.g.
    /// `https://rocket-server.example.ts.net:8443/`.
    ///
    /// # Errors
    ///
    /// Returns [`OwuiError::NotConfigured`] if the URL is unparsable or not
    /// `http`/`https`.
    pub fn new(base_url: &str) -> Result<Self, OwuiError> {
        Self::with_timeouts(base_url, HttpTimeouts::default())
    }

    /// Create a transport with explicit connection/request/stream-idle
    /// timeouts.
    ///
    /// # Errors
    ///
    /// Returns [`OwuiError::NotConfigured`] if the URL is unparsable or not
    /// `http`/`https`.
    pub fn with_timeouts(base_url: &str, timeouts: HttpTimeouts) -> Result<Self, OwuiError> {
        let parsed = url::Url::parse(base_url)
            .map_err(|e| OwuiError::NotConfigured(format!("invalid server URL: {e}")))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(OwuiError::NotConfigured(format!(
                "unsupported URL scheme `{}`",
                parsed.scheme()
            )));
        }
        let mut base = parsed.as_str().to_string();
        while base.ends_with('/') {
            base.pop();
        }
        // No cookie store, no browser-looking headers: reqwest's defaults are
        // safe for Open WebUI native-client detection.
        let client = reqwest::Client::builder()
            .connect_timeout(timeouts.connect)
            .build()
            .map_err(|e| OwuiError::Network(e.to_string()))?;
        Ok(Self {
            base,
            client,
            timeouts,
        })
    }

    /// The normalized base URL this transport targets (no trailing slash).
    #[must_use]
    pub fn base_url(&self) -> &str {
        &self.base
    }

    /// The configured timeouts.
    #[must_use]
    pub fn timeouts(&self) -> HttpTimeouts {
        self.timeouts
    }

    fn full_url(&self, path: &str) -> Result<reqwest::Url, OwuiError> {
        let path = if path.starts_with('/') {
            path.to_string()
        } else {
            format!("/{path}")
        };
        reqwest::Url::parse(&format!("{}{}", self.base, path))
            .map_err(|e| OwuiError::NotConfigured(format!("invalid path `{path}`: {e}")))
    }

    fn apply_auth(builder: reqwest::RequestBuilder, auth: &AuthSource) -> reqwest::RequestBuilder {
        match auth {
            AuthSource::Anonymous => builder,
            // `sk-...` keys ride as bearer tokens on REST only (rule 2).
            AuthSource::ApiKey(key) => builder.bearer_auth(key),
            AuthSource::Session(tokens) => builder.bearer_auth(&tokens.access_token),
        }
    }

    fn apply_headers(
        mut builder: reqwest::RequestBuilder,
        headers: &[(String, String)],
    ) -> Result<reqwest::RequestBuilder, OwuiError> {
        for (name, value) in headers {
            if is_browser_marker(name) {
                return Err(OwuiError::InvalidInput(format!(
                    "browser-marker header `{name}` rejected (native-client detection)"
                )));
            }
            if name.contains(['\r', '\n']) || value.contains(['\r', '\n']) {
                return Err(OwuiError::InvalidInput(
                    "header name/value must not contain CR/LF".into(),
                ));
            }
            let name = reqwest::header::HeaderName::from_bytes(name.as_bytes())
                .map_err(|e| OwuiError::InvalidInput(format!("invalid header name: {e}")))?;
            let value = reqwest::header::HeaderValue::from_str(value)
                .map_err(|e| OwuiError::InvalidInput(format!("invalid header value: {e}")))?;
            builder = builder.header(name, value);
        }
        Ok(builder)
    }

    fn apply_body(
        builder: reqwest::RequestBuilder,
        body: &TransportBody,
    ) -> Result<reqwest::RequestBuilder, OwuiError> {
        match body.encode()? {
            Some(encoded) => Ok(builder
                .header(reqwest::header::CONTENT_TYPE, encoded.content_type)
                .body(encoded.bytes)),
            None => Ok(builder),
        }
    }
}

/// Whether a header name is a browser marker `Open WebUI` rejects on native
/// session calls (`Origin`, `Referer`, `Sec-Fetch-*`, `X-WebUI-Client`,
/// `Cookie`).
#[cfg(not(target_arch = "wasm32"))]
fn is_browser_marker(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "origin"
        || lower == "referer"
        || lower == "cookie"
        || lower == "x-webui-client"
        || lower.starts_with("sec-fetch-")
}

#[cfg(not(target_arch = "wasm32"))]
impl fmt::Debug for HttpTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpTransport")
            .field("base", &self.base.as_str())
            .field("timeouts", &self.timeouts)
            .finish_non_exhaustive()
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[async_trait]
impl Transport for HttpTransport {
    async fn request(&self, req: TransportRequest) -> Result<TransportResponse, OwuiError> {
        let url = self.full_url(&req.full_path())?;
        let mut builder = self
            .client
            .request(method_to_reqwest(req.method), url)
            .header(reqwest::header::ACCEPT, "application/json");
        builder = Self::apply_headers(builder, &req.headers)?;
        builder = Self::apply_body(builder, &req.body)?;
        builder = Self::apply_auth(builder, &req.auth);
        let request_timeout = self.timeouts.request;
        let result = tokio::time::timeout(request_timeout, async {
            let resp = builder
                .send()
                .await
                .map_err(|e| OwuiError::Network(e.to_string()))?;
            let status = resp.status().as_u16();
            let body = resp
                .bytes()
                .await
                .map_err(|e| OwuiError::Network(e.to_string()))?;
            Ok::<(u16, Vec<u8>), OwuiError>((status, body.to_vec()))
        })
        .await
        .map_err(|_| {
            OwuiError::Network(format!(
                "request timed out after {}s",
                request_timeout.as_secs()
            ))
        })??;
        let resp = TransportResponse {
            status: result.0,
            body: result.1,
        };
        ensure_success(resp)
    }

    async fn stream(&self, req: TransportRequest) -> Result<ByteStream, OwuiError> {
        use futures::StreamExt as _;
        let url = self.full_url(&req.full_path())?;
        let mut builder = self.client.request(method_to_reqwest(req.method), url);
        builder = Self::apply_headers(builder, &req.headers)?;
        builder = Self::apply_body(builder, &req.body)?;
        builder = Self::apply_auth(builder, &req.auth);
        let request_timeout = self.timeouts.request;
        let resp = tokio::time::timeout(request_timeout, builder.send())
            .await
            .map_err(|_| {
                OwuiError::Network(format!(
                    "stream request timed out after {}s",
                    request_timeout.as_secs()
                ))
            })?
            .map_err(|e| OwuiError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let body = tokio::time::timeout(request_timeout, resp.bytes())
                .await
                .map_err(|_| {
                    OwuiError::Network(format!(
                        "error body timed out after {}s",
                        request_timeout.as_secs()
                    ))
                })?
                .map_err(|e| OwuiError::Network(e.to_string()))?;
            return Err(OwuiError::Http {
                status,
                body_snippet: body_snippet(&body),
            });
        }
        let idle_timeout = self.timeouts.stream_idle;
        let raw_stream = resp.bytes_stream();
        let mapped = raw_stream
            .map(|chunk| {
                chunk
                    .map(|bytes| bytes.to_vec())
                    .map_err(|e| OwuiError::Network(e.to_string()))
            })
            .boxed();
        let stream =
            futures::stream::unfold((mapped, false), move |(mut stream, done)| async move {
                if done {
                    return None;
                }
                match tokio::time::timeout(idle_timeout, stream.next()).await {
                    Ok(Some(item)) => Some((item, (stream, false))),
                    Ok(None) => None,
                    Err(_) => Some((
                        Err(OwuiError::Network(format!(
                            "stream idle timeout after {}s",
                            idle_timeout.as_secs()
                        ))),
                        (stream, true),
                    )),
                }
            })
            .boxed();
        Ok(stream)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn method_to_reqwest(method: HttpMethod) -> reqwest::Method {
    match method {
        HttpMethod::Get => reqwest::Method::GET,
        HttpMethod::Post => reqwest::Method::POST,
        HttpMethod::Put => reqwest::Method::PUT,
        HttpMethod::Patch => reqwest::Method::PATCH,
        HttpMethod::Delete => reqwest::Method::DELETE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::SessionTokens;

    #[test]
    fn http_method_display() {
        assert_eq!(HttpMethod::Get.to_string(), "GET");
        assert_eq!(HttpMethod::Delete.to_string(), "DELETE");
    }

    #[test]
    fn base_url_normalization_strips_trailing_slash() {
        let t = HttpTransport::new("https://example.test:8443/").unwrap();
        assert_eq!(t.base_url(), "https://example.test:8443");
        let t = HttpTransport::new("https://example.test/api/").unwrap();
        assert_eq!(t.base_url(), "https://example.test/api");
    }

    #[test]
    fn full_url_concatenation_preserves_base_path_prefix() {
        let t = HttpTransport::new("https://example.test/owui/").unwrap();
        let u = t.full_url("/api/v1/models").unwrap();
        assert_eq!(u.as_str(), "https://example.test/owui/api/v1/models");
    }

    #[test]
    fn rejects_bad_schemes() {
        assert!(HttpTransport::new("ftp://example.test").is_err());
        assert!(HttpTransport::new("not a url").is_err());
    }

    #[test]
    fn default_timeouts_match_contract() {
        let t = HttpTimeouts::default();
        assert_eq!(t.connect, Duration::from_secs(10));
        assert_eq!(t.request, Duration::from_secs(30));
        assert_eq!(t.stream_idle, Duration::from_secs(120));
        let transport = HttpTransport::new("https://example.test").unwrap();
        assert_eq!(transport.timeouts(), t);
    }

    #[test]
    fn ensure_success_maps_http_error() {
        let resp = TransportResponse {
            status: 404,
            body: b"nope".to_vec(),
        };
        let err = ensure_success(resp).unwrap_err();
        assert!(matches!(err, OwuiError::Http { status: 404, .. }));
    }

    #[test]
    fn auth_source_variants_cover_rule_2_split() {
        // Compile-time witness: an API key and a session are distinct types of
        // credential; the realtime layer only accepts `SessionTokens`.
        let api = AuthSource::ApiKey("sk-secret".into());
        let session = AuthSource::Session(SessionTokens {
            session_id: "sess-1".into(),
            access_token: "at".into(),
            refresh_token: Some("rt".into()),
            expires_at_unix_ms: 1,
            refresh_expires_at_unix_ms: 2,
        });
        assert_ne!(api, session);
    }

    #[test]
    fn path_segment_encoding_uses_percent_20_not_plus() {
        assert_eq!(encode_path_segment("a b"), "a%20b");
        assert_eq!(encode_path_segment("a/b"), "a%2Fb");
        assert_eq!(encode_path_segment("a+b"), "a%2Bb");
        assert_eq!(encode_path_segment("abc-._~"), "abc-._~");
        assert_eq!(encode_path_segment("ü"), "%C3%BC");
    }

    #[test]
    fn uuid_validation_accepts_canonical_and_rejects_others() {
        assert!(validate_uuid("11111111-2222-4333-8444-555555555555").is_ok());
        assert!(validate_uuid("AAAAAAAA-BBBB-4CCC-8DDD-EEEEEEEEEEEE").is_ok());
        for bad in [
            "",
            "c1",
            "11111111-2222-4333-8444-55555555555",
            "11111111-2222-4333-8444-5555555555555",
            "11111111x2222-4333-8444-555555555555",
            "zzzzzzzz-2222-4333-8444-555555555555",
        ] {
            assert!(
                matches!(validate_uuid(bad), Err(OwuiError::InvalidInput(_))),
                "expected rejection for {bad:?}"
            );
        }
    }

    #[test]
    fn body_empty_encodes_to_none_and_json_sets_content_type() {
        assert!(TransportBody::Empty.is_empty());
        assert_eq!(TransportBody::Empty.encode().unwrap(), None);
        let body = TransportBody::json(serde_json::json!({ "a": 1 }));
        assert!(!body.is_empty());
        assert_eq!(body.json_value().unwrap()["a"], 1);
        let encoded = body.encode().unwrap().unwrap();
        assert_eq!(encoded.content_type, "application/json");
        assert_eq!(encoded.bytes, br#"{"a":1}"#);
        assert!(TransportBody::Empty.json_value().is_none());
    }

    #[test]
    fn body_bytes_passes_through_and_rejects_crlf_content_type() {
        let body = TransportBody::Bytes {
            content_type: "application/octet-stream".into(),
            bytes: vec![0, 1, 2, 255],
        };
        let encoded = body.encode().unwrap().unwrap();
        assert_eq!(encoded.content_type, "application/octet-stream");
        assert_eq!(encoded.bytes, vec![0, 1, 2, 255]);
        let bad = TransportBody::Bytes {
            content_type: "text/plain\r\nX-Evil: 1".into(),
            bytes: vec![],
        };
        assert!(matches!(bad.encode(), Err(OwuiError::InvalidInput(_))));
    }

    #[test]
    fn multipart_encoding_is_deterministic_and_rfc7578_shaped() {
        let parts = vec![
            MultipartPart {
                name: "file".into(),
                filename: Some("doc \"v1\".txt".into()),
                content_type: Some("text/plain".into()),
                bytes: b"hello".to_vec(),
            },
            MultipartPart {
                name: "metadata".into(),
                filename: None,
                content_type: None,
                bytes: br#"{"k":1}"#.to_vec(),
            },
        ];
        let body = TransportBody::Multipart { parts };
        let encoded = body.encode().unwrap().unwrap();
        assert_eq!(encoded, body.encode().unwrap().unwrap(), "deterministic");
        assert!(encoded
            .content_type
            .starts_with("multipart/form-data; boundary=dokk-"));
        let boundary = encoded
            .content_type
            .split("boundary=")
            .nth(1)
            .unwrap()
            .to_string();
        let text = String::from_utf8(encoded.bytes.clone()).unwrap();
        assert!(text.contains(&format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"doc \\\"v1\\\".txt\"\r\nContent-Type: text/plain\r\n\r\nhello\r\n"
        )));
        assert!(text.contains(&format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"metadata\"\r\n\r\n{{\"k\":1}}\r\n"
        )));
        assert!(text.ends_with(&format!("--{boundary}--\r\n")));
        // The boundary never collides with part payloads (RFC 2046).
        if let TransportBody::Multipart { parts } = &body {
            for part in parts {
                assert!(!part
                    .bytes
                    .windows(boundary.len())
                    .any(|w| w == boundary.as_bytes()));
            }
        }
    }

    #[test]
    fn multipart_part_content_type_rejects_crlf_header_injection() {
        let body = TransportBody::Multipart {
            parts: vec![MultipartPart {
                name: "file".into(),
                filename: Some("a.txt".into()),
                // A crafted value could terminate the part headers and
                // forge an extra part; rejected like `Bytes` content types.
                content_type: Some("text/plain\r\nX-Forged: 1".into()),
                bytes: b"hi".to_vec(),
            }],
        };
        let err = body.encode().unwrap_err();
        assert!(matches!(err, OwuiError::InvalidInput(_)), "{err:?}");
    }

    #[test]
    fn multipart_boundary_depends_on_part_shape_not_payload_bytes() {
        let shape = |bytes: &[u8]| MultipartPart {
            name: "file".into(),
            filename: Some("a.bin".into()),
            content_type: Some("application/octet-stream".into()),
            bytes: bytes.to_vec(),
        };
        // Same shape, different content → same boundary (payload is not
        // hashed; the salt loop guarantees non-collision instead).
        assert_eq!(
            multipart_boundary(&[shape(b"aaaa")]),
            multipart_boundary(&[shape(b"zzzz")])
        );
        // A different payload length or name changes the boundary.
        assert_ne!(
            multipart_boundary(&[shape(b"aaaa")]),
            multipart_boundary(&[shape(b"aaa")])
        );
        let mut renamed = shape(b"aaaa");
        renamed.name = "other".into();
        assert_ne!(
            multipart_boundary(&[shape(b"aaaa")]),
            multipart_boundary(&[renamed])
        );
    }

    #[test]
    fn query_builder_encodes_in_insertion_order() {
        let req = TransportRequest::get("/api/v1/chats/", AuthSource::Anonymous)
            .with_query("page", "2")
            .with_query("q", "a b&c");
        assert_eq!(req.full_path(), "/api/v1/chats/?page=2&q=a+b%26c");
        let plain = TransportRequest::get("/health", AuthSource::Anonymous);
        assert_eq!(plain.full_path(), "/health");
        // A query already embedded in the path is preserved, not doubled.
        let embedded = TransportRequest::get("/x?a=1", AuthSource::Anonymous).with_query("b", "2");
        assert_eq!(embedded.full_path(), "/x?a=1&b=2");
    }

    #[test]
    fn request_builders_carry_headers_and_body() {
        let req = TransportRequest::post("/x", AuthSource::Anonymous, serde_json::json!({}))
            .with_header("X-Dokk", "1")
            .with_body(TransportBody::Empty);
        assert_eq!(req.headers, vec![("X-Dokk".to_string(), "1".to_string())]);
        assert!(req.body.is_empty());
        assert_eq!(req.method, HttpMethod::Post);
        let get = TransportRequest::get("/y", AuthSource::Anonymous);
        assert_eq!(get.method, HttpMethod::Get);
        assert!(get.query.is_empty() && get.headers.is_empty());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test]
    async fn browser_marker_and_crlf_headers_rejected_before_send() {
        let transport = HttpTransport::new("https://example.test").unwrap();
        for (name, value) in [
            ("Origin", "https://evil.test"),
            ("Referer", "https://evil.test"),
            ("Sec-Fetch-Mode", "cors"),
            ("X-WebUI-Client", "browser"),
            ("Cookie", "token=x"),
            ("X-Ok", "bad\r\nvalue"),
        ] {
            let err = transport
                .request(
                    TransportRequest::get("/api/v1/models", AuthSource::Anonymous)
                        .with_header(name, value),
                )
                .await
                .unwrap_err();
            assert!(matches!(err, OwuiError::InvalidInput(_)), "{name}: {err:?}");
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    mod network_behavior {
        use super::*;
        use std::sync::Arc;
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        use tokio::net::TcpListener;

        #[tokio::test]
        async fn buffered_request_times_out_to_network_error() {
            let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            let port = listener.local_addr().unwrap().port();
            // Accept and never respond.
            let server = tokio::spawn(async move {
                let (_socket, _) = listener.accept().await.unwrap();
                tokio::time::sleep(Duration::from_secs(5)).await;
            });
            let timeouts = HttpTimeouts {
                connect: Duration::from_millis(500),
                request: Duration::from_millis(100),
                stream_idle: Duration::from_millis(100),
            };
            let transport =
                HttpTransport::with_timeouts(&format!("http://127.0.0.1:{port}"), timeouts)
                    .unwrap();
            let err = transport
                .request(TransportRequest::get(
                    "/api/v1/models",
                    AuthSource::Anonymous,
                ))
                .await
                .unwrap_err();
            assert!(matches!(err, OwuiError::Network(_)), "{err:?}");
            server.abort();
        }

        #[tokio::test]
        async fn stream_idle_read_times_out_to_network_error() {
            use futures::StreamExt as _;
            let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut buf = [0_u8; 1024];
                let _ = socket.read(&mut buf).await;
                socket
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\
                          Transfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n",
                    )
                    .await
                    .unwrap();
                // Keep the connection open without completing the chunk.
                tokio::time::sleep(Duration::from_secs(5)).await;
            });
            let timeouts = HttpTimeouts {
                connect: Duration::from_millis(500),
                request: Duration::from_millis(500),
                stream_idle: Duration::from_millis(100),
            };
            let transport =
                HttpTransport::with_timeouts(&format!("http://127.0.0.1:{port}"), timeouts)
                    .unwrap();
            let mut stream = transport
                .stream(TransportRequest::get("/stream", AuthSource::Anonymous))
                .await
                .unwrap();
            let mut saw_network = false;
            while let Some(item) = stream.next().await {
                if matches!(item, Err(OwuiError::Network(_))) {
                    saw_network = true;
                    break;
                }
            }
            assert!(saw_network, "idle stream must yield a Network error");
            server.abort();
        }

        #[tokio::test]
        async fn request_sends_query_headers_and_encoded_body_on_the_wire() {
            let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let recorded = Arc::new(std::sync::Mutex::new(None::<(String, String)>));
            let recorded_server = Arc::clone(&recorded);
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut buf = Vec::new();
                let mut chunk = [0_u8; 1024];
                let head_end = loop {
                    let n = socket.read(&mut chunk).await.unwrap();
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n").map(|i| i + 4)
                    {
                        break pos;
                    }
                };
                let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
                let content_length = head
                    .to_ascii_lowercase()
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length:"))
                    .and_then(|v| v.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                while buf.len() - head_end < content_length {
                    let n = socket.read(&mut chunk).await.unwrap();
                    buf.extend_from_slice(&chunk[..n]);
                }
                let body = String::from_utf8_lossy(&buf[head_end..]).into_owned();
                *recorded_server.lock().unwrap() = Some((head, body));
                let response =
                    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.shutdown().await;
            });
            let transport = HttpTransport::new(&format!("http://127.0.0.1:{port}")).unwrap();
            let req =
                TransportRequest::new(HttpMethod::Post, "/api/v1/files/", AuthSource::Anonymous)
                    .with_query("process", "true")
                    .with_header("X-Dokk-Test", "1")
                    .with_body(TransportBody::Bytes {
                        content_type: "application/octet-stream".into(),
                        bytes: b"payload".to_vec(),
                    });
            transport.request(req).await.unwrap();
            server.await.unwrap();
            let (head, body) = recorded.lock().unwrap().clone().unwrap();
            let lower = head.to_ascii_lowercase();
            assert!(
                head.starts_with("POST /api/v1/files/?process=true HTTP/1.1"),
                "{head}"
            );
            assert!(lower.contains("\r\nx-dokk-test: 1\r\n"), "{head}");
            assert!(
                lower.contains("\r\ncontent-type: application/octet-stream\r\n"),
                "{head}"
            );
            assert_eq!(body, "payload");
        }
    }
}
