//! [`Transport`] trait — the single networking seam of this crate.

use async_trait::async_trait;

use crate::error::DokkClientError;

use super::types::{TransportRequest, TransportResponse};

/// Byte stream for SSE responses.
pub type ByteStream = futures::stream::BoxStream<'static, Result<Vec<u8>, DokkClientError>>;

/// Async trait for REST requests. Implementations must be `Send + Sync`.
#[async_trait]
pub trait Transport: Send + Sync {
    /// Buffered request. Maps non-2xx to [`DokkClientError::Http`].
    async fn request(&self, req: TransportRequest) -> Result<TransportResponse, DokkClientError>;

    /// Streaming request (SSE). Default buffers into one chunk; HTTP transport overrides for real streaming.
    async fn stream(&self, req: TransportRequest) -> Result<ByteStream, DokkClientError> {
        let resp = self.request(req).await?;
        Ok(Box::pin(futures::stream::iter([Ok(resp.body)])))
    }
}

#[allow(clippy::missing_errors_doc)]
/// Returns [`DokkClientError::Http`] on non-2xx status.
pub fn ensure_success(resp: TransportResponse) -> Result<TransportResponse, DokkClientError> {
    if resp.is_success() {
        Ok(resp)
    } else {
        Err(DokkClientError::http(resp.status, &resp.body))
    }
}
