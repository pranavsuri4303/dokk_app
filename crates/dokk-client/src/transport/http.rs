//! reqwest-backed HTTP transport (native platforms only).
//!
//! WASM gets a `fetch`-based implementor later. This module never
//! compiles on `wasm32`.

#![cfg(not(target_arch = "wasm32"))]

use std::fmt;
use std::time::Duration;

use async_trait::async_trait;

use crate::auth::AuthSource;
use crate::error::{body_snippet, DokkClientError};

use super::trait_mod::{ensure_success, ByteStream, Transport};
use super::types::{HttpMethod, TransportBody, TransportRequest, TransportResponse};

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
pub struct HttpTransport {
    /// Base URL without a trailing slash; a non-empty path prefix (reverse
    /// proxy setups) is preserved because we concatenate, never `Url::join`
    /// (which would drop the base path on absolute-path joins).
    base: String,
    client: reqwest::Client,
    timeouts: HttpTimeouts,
}

impl HttpTransport {
    /// Create a transport for `base_url`, e.g.
    /// `https://rocket-server.example.ts.net:8443/`.
    ///
    /// # Errors
    ///
    /// Returns [`DokkClientError::NotConfigured`] if the URL is unparsable or not
    /// `http`/`https`.
    pub fn new(base_url: &str) -> Result<Self, DokkClientError> {
        Self::with_timeouts(base_url, HttpTimeouts::default())
    }

    /// Create a transport with explicit connection/request/stream-idle
    /// timeouts.
    ///
    /// # Errors
    ///
    /// Returns [`DokkClientError::NotConfigured`] if the URL is unparsable or not
    /// `http`/`https`.
    pub fn with_timeouts(base_url: &str, timeouts: HttpTimeouts) -> Result<Self, DokkClientError> {
        let parsed = url::Url::parse(base_url)
            .map_err(|e| DokkClientError::NotConfigured(format!("invalid server URL: {e}")))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(DokkClientError::NotConfigured(format!(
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
            .map_err(|e| DokkClientError::Network(e.to_string()))?;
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

    pub(crate) fn full_url(&self, path: &str) -> Result<reqwest::Url, DokkClientError> {
        let path = if path.starts_with('/') {
            path.to_string()
        } else {
            format!("/{path}")
        };
        reqwest::Url::parse(&format!("{}{}", self.base, path))
            .map_err(|e| DokkClientError::NotConfigured(format!("invalid path `{path}`: {e}")))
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
    ) -> Result<reqwest::RequestBuilder, DokkClientError> {
        for (name, value) in headers {
            if is_browser_marker(name) {
                return Err(DokkClientError::InvalidInput(format!(
                    "browser-marker header `{name}` rejected (native-client detection)"
                )));
            }
            if name.contains(['\r', '\n']) || value.contains(['\r', '\n']) {
                return Err(DokkClientError::InvalidInput(
                    "header name/value must not contain CR/LF".into(),
                ));
            }
            let name = reqwest::header::HeaderName::from_bytes(name.as_bytes())
                .map_err(|e| DokkClientError::InvalidInput(format!("invalid header name: {e}")))?;
            let value = reqwest::header::HeaderValue::from_str(value)
                .map_err(|e| DokkClientError::InvalidInput(format!("invalid header value: {e}")))?;
            builder = builder.header(name, value);
        }
        Ok(builder)
    }

    fn apply_body(
        builder: reqwest::RequestBuilder,
        body: &TransportBody,
    ) -> Result<reqwest::RequestBuilder, DokkClientError> {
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
fn is_browser_marker(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "origin"
        || lower == "referer"
        || lower == "cookie"
        || lower == "x-webui-client"
        || lower.starts_with("sec-fetch-")
}

impl fmt::Debug for HttpTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpTransport")
            .field("base", &self.base.as_str())
            .field("timeouts", &self.timeouts)
            .finish_non_exhaustive()
    }
}

#[async_trait]
impl Transport for HttpTransport {
    async fn request(&self, req: TransportRequest) -> Result<TransportResponse, DokkClientError> {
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
                .map_err(|e| DokkClientError::Network(e.to_string()))?;
            let status = resp.status().as_u16();
            let body = resp
                .bytes()
                .await
                .map_err(|e| DokkClientError::Network(e.to_string()))?;
            Ok::<(u16, Vec<u8>), DokkClientError>((status, body.to_vec()))
        })
        .await
        .map_err(|_| {
            DokkClientError::Network(format!(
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

    async fn stream(&self, req: TransportRequest) -> Result<ByteStream, DokkClientError> {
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
                DokkClientError::Network(format!(
                    "stream request timed out after {}s",
                    request_timeout.as_secs()
                ))
            })?
            .map_err(|e| DokkClientError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let body = tokio::time::timeout(request_timeout, resp.bytes())
                .await
                .map_err(|_| {
                    DokkClientError::Network(format!(
                        "error body timed out after {}s",
                        request_timeout.as_secs()
                    ))
                })?
                .map_err(|e| DokkClientError::Network(e.to_string()))?;
            return Err(DokkClientError::Http {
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
                    .map_err(|e| DokkClientError::Network(e.to_string()))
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
                        Err(DokkClientError::Network(format!(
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

fn method_to_reqwest(method: HttpMethod) -> reqwest::Method {
    match method {
        HttpMethod::Get => reqwest::Method::GET,
        HttpMethod::Post => reqwest::Method::POST,
        HttpMethod::Put => reqwest::Method::PUT,
        HttpMethod::Patch => reqwest::Method::PATCH,
        HttpMethod::Delete => reqwest::Method::DELETE,
    }
}
