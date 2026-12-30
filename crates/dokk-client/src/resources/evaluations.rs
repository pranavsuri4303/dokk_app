//! `evaluations` domain — R6 stub. No endpoints or wire fields are modeled
//! until the owning lane lands its contract slice (R3/R4).

use std::sync::Arc;

use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::transport::Transport;

/// `evaluations` domain client (stub). Owning lane: Wave 2c-1 (agentic surface, read/list/detail/render only).
#[derive(Clone)]
pub struct EvaluationsResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl EvaluationsResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// Placeholder surface until Wave 2c-1 (agentic surface, read/list/detail/render only) implements this domain.
    ///
    /// # Errors
    ///
    /// Always [`DokkClientError::NotImplemented`].
    // The async signature is the resource seam; the owning lane adds
    // real awaits when it implements this domain. Both lints fire on
    // an await-less async fn in an inherent impl on clippy 1.100
    // (`unused_async_trait_impl` is not limited to trait impls).
    #[allow(clippy::unused_async, clippy::unused_async_trait_impl)]
    pub async fn list(&self) -> Result<serde_json::Value, DokkClientError> {
        // Held for the owning lane; no request is issued and no endpoint
        // is invented (R3/R6).
        let _ = (&self.transport, &self.auth);
        Err(DokkClientError::NotImplemented(
            "evaluations: implemented by Wave 2c-1 (agentic surface, read/list/detail/render only)"
                .into(),
        ))
    }
}
