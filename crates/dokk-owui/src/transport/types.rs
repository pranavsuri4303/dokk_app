//! Transport data types shared across the transport layer.
//!
//! All request/response shapes, HTTP method vocabulary, and body variants live
//! here so the trait, encoding, and HTTP modules can share them.

use std::fmt;

use serde::de::DeserializeOwned;

use crate::auth::AuthSource;
use crate::error::OwuiError;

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
