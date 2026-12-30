#![allow(missing_docs)]

use std::sync::Arc;

use super::types::{
    DokkClientModel, DokkClientModelDetail, ModelsListResponse, MODELS_PATH, MODEL_DETAIL_PATH,
};
use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::resources::send_json;
use crate::transport::{Transport, TransportRequest};

/// Client for the models domain.
#[derive(Clone)]
pub struct ModelsResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl ModelsResource {
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// List all models the server exposes.
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn list(&self) -> Result<Vec<DokkClientModel>, DokkClientError> {
        let list: ModelsListResponse = send_json(
            self.transport.as_ref(),
            TransportRequest::get(MODELS_PATH, self.auth.clone()),
        )
        .await?;
        Ok(list.data)
    }

    /// Fetch a single model by id via `?id=<id>` query parameter.
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] with status 404 when the model is unknown, 401
    /// when the caller has neither read nor write access. Also
    /// [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn get_by_id(&self, id: &str) -> Result<DokkClientModelDetail, DokkClientError> {
        let req = TransportRequest::get(MODEL_DETAIL_PATH, self.auth.clone()).with_query("id", id);
        send_json(self.transport.as_ref(), req).await
    }
}
