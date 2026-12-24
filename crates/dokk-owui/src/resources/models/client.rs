#![allow(missing_docs)]

use std::sync::Arc;

use super::types::{
    ModelsListResponse, OwuiModel, OwuiModelDetail, MODELS_PATH, MODEL_DETAIL_PATH,
};
use crate::auth::AuthSource;
use crate::error::OwuiError;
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
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn list(&self) -> Result<Vec<OwuiModel>, OwuiError> {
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
    /// [`OwuiError::Http`] with status 404 when the model is unknown, 401
    /// when the caller has neither read nor write access. Also
    /// [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn get_by_id(&self, id: &str) -> Result<OwuiModelDetail, OwuiError> {
        let req = TransportRequest::get(MODEL_DETAIL_PATH, self.auth.clone()).with_query("id", id);
        send_json(self.transport.as_ref(), req).await
    }
}
