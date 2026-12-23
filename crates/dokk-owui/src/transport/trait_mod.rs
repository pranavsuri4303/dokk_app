//! [`Transport`] trait — the single networking seam of this crate.

use async_trait::async_trait;

use crate::error::OwuiError;

use super::types::{TransportRequest, TransportResponse};

/// Byte stream for SSE responses.
pub type ByteStream = futures::stream::BoxStream<'static, Result<Vec<u8>, OwuiError>>;

/// Async trait for REST requests. Implementations must be `Send + Sync`.
#[async_trait]
pub trait Transport: Send + Sync {
    /// Buffered request. Maps non-2xx to [`OwuiError::Http`].
    async fn request(&self, req: TransportRequest) -> Result<TransportResponse, OwuiError>;

    /// Streaming request (SSE). Default buffers into one chunk; HTTP transport overrides for real streaming.
    async fn stream(&self, req: TransportRequest) -> Result<ByteStream, OwuiError> {
        let resp = self.request(req).await?;
        Ok(Box::pin(futures::stream::iter([Ok(resp.body)])))
    }
}

#[allow(clippy::missing_errors_doc)]
/// Returns [`OwuiError::Http`] on non-2xx status.
pub fn ensure_success(resp: TransportResponse) -> Result<TransportResponse, OwuiError> {
    if resp.is_success() {
        Ok(resp)
    } else {
        Err(OwuiError::http(resp.status, &resp.body))
    }
}
