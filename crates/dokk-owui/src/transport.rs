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

/// A single transport-level request.
#[derive(Debug, Clone)]
pub struct TransportRequest {
    /// HTTP verb.
    pub method: HttpMethod,
    /// URL path beginning with `/`, e.g. `/api/v1/models`. It is joined onto
    /// the transport's base URL.
    pub path: String,
    /// JSON body, sent as `application/json` when present.
    pub body: Option<serde_json::Value>,
    /// Credential carried by this request.
    pub auth: AuthSource,
}

impl TransportRequest {
    /// Convenience constructor for a body-less `GET`.
    #[must_use]
    pub fn get(path: impl Into<String>, auth: AuthSource) -> Self {
        Self {
            method: HttpMethod::Get,
            path: path.into(),
            body: None,
            auth,
        }
    }

    /// Convenience constructor for a JSON `POST`.
    #[must_use]
    pub fn post(path: impl Into<String>, auth: AuthSource, body: serde_json::Value) -> Self {
        Self {
            method: HttpMethod::Post,
            path: path.into(),
            body: Some(body),
            auth,
        }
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
/// Used before interpolating ids into request paths.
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
        let url = self.full_url(&req.path)?;
        let mut builder = self
            .client
            .request(method_to_reqwest(req.method), url)
            .header(reqwest::header::ACCEPT, "application/json");
        if let Some(body) = &req.body {
            builder = builder.json(body);
        }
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
        let url = self.full_url(&req.path)?;
        let mut builder = self.client.request(method_to_reqwest(req.method), url);
        if let Some(body) = &req.body {
            builder = builder.json(body);
        }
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

    #[cfg(not(target_arch = "wasm32"))]
    mod network_behavior {
        use super::*;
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
    }
}
