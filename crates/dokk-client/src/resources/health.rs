//! `health` domain — R6 stub. No endpoints or wire fields are modeled
//! until the owning lane lands its contract slice (R3/R4).
//!
//! The unauthenticated `/health` probe already exists as
//! [`crate::DokkClient::health`]; this stub covers the rest of the domain.

use std::sync::Arc;

use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::transport::Transport;

/// `health` domain client (stub). Owning lane: Wave 2c-3 (admin/assess).
#[derive(Clone)]
pub struct HealthResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl HealthResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// Placeholder surface until Wave 2c-3 (admin/assess) implements this domain.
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
            "health: implemented by Wave 2c-3 (admin/assess)".into(),
        ))
    }
}
