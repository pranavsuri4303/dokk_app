//! The transport trait — the single networking seam of this crate.
//!
//! Implementations must be cheap to share across tasks (`Send + Sync`).
//! The WASM boundary stays clean: no native-only deps appear in this file.

use async_trait::async_trait;

use crate::error::OwuiError;

use super::types::{TransportRequest, TransportResponse};

/// A boxed, unbounded byte stream used for streaming (SSE) responses.
pub type ByteStream = futures::stream::BoxStream<'static, Result<Vec<u8>, OwuiError>>;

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
