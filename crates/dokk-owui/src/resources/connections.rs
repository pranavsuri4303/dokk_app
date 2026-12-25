//! `connections` domain — R6 stub until Wave F client catch-up; no wire fields modeled (R3/R4).

use std::sync::Arc;

use crate::auth::AuthSource;
use crate::error::OwuiError;
use crate::transport::Transport;

/// `connections` domain client (stub).
#[derive(Clone)]
pub struct ConnectionsResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl ConnectionsResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// Placeholder until Wave F client catch-up implements this domain.
    ///
    /// # Errors
    ///
    /// Always [`OwuiError::NotImplemented`].
    #[allow(clippy::unused_async, clippy::unused_async_trait_impl)]
    pub async fn list(&self) -> Result<serde_json::Value, OwuiError> {
        let _ = (&self.transport, &self.auth);
        Err(OwuiError::NotImplemented(
            "connections: implemented by Wave F client catch-up".into(),
        ))
    }
}
