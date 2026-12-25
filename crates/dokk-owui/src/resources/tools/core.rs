//! `ToolsResource` — MCP tool server CRUD client.

use std::sync::Arc;

use crate::auth::AuthSource;
use crate::error::OwuiError;
use crate::resources::send_json;
use crate::transport::{encode_path_segment, HttpMethod, Transport, TransportRequest};

use super::types::{ToolCreateForm, ToolServer, ToolUpdateForm};

/// Client for the `tools` domain, bound to a transport + credential by
/// [`crate::OwuiClient::tools`].
#[derive(Clone)]
pub struct ToolsResource {
    pub(super) transport: Arc<dyn Transport>,
    pub(super) auth: AuthSource,
}

impl ToolsResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// `GET /api/v1/tools/servers`
    ///
    /// # Errors
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn list_servers(&self) -> Result<Vec<ToolServer>, OwuiError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/tools/servers", self.auth.clone()),
        )
        .await
    }

    /// `POST /api/v1/tools/servers`
    ///
    /// # Errors
    /// [`OwuiError::Http`] (400 empty name/url, 422) / [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn create_server(&self, form: &ToolCreateForm) -> Result<ToolServer, OwuiError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(
                "/api/v1/tools/servers",
                self.auth.clone(),
                serde_json::to_value(form)?,
            ),
        )
        .await
    }

    /// `GET /api/v1/tools/servers/{id}`
    ///
    /// # Errors
    /// [`OwuiError::Http`] (404) / [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn get_server(&self, id: &str) -> Result<ToolServer, OwuiError> {
        let path = format!("/api/v1/tools/servers/{}", encode_path_segment(id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// `POST /api/v1/tools/servers/{id}/update` — only present fields applied.
    ///
    /// # Errors
    /// [`OwuiError::Http`] (400, 404, 422) / [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn update_server(
        &self,
        id: &str,
        update: &ToolUpdateForm,
    ) -> Result<ToolServer, OwuiError> {
        let path = format!("/api/v1/tools/servers/{}/update", encode_path_segment(id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), serde_json::to_value(update)?),
        )
        .await
    }

    /// `DELETE /api/v1/tools/servers/{id}`
    ///
    /// # Errors
    /// [`OwuiError::Http`] (404) / [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn delete_server(&self, id: &str) -> Result<bool, OwuiError> {
        let path = format!("/api/v1/tools/servers/{}", encode_path_segment(id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(HttpMethod::Delete, path, self.auth.clone()),
        )
        .await
    }
}
