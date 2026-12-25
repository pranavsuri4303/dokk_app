use std::sync::Arc;

use super::types::{
    PromptAccessResponse, PromptForm, PromptHistoryModel, PromptHistoryResponse, PromptMetaForm,
    PromptModel, PromptVersionForm,
};
use crate::auth::AuthSource;
use crate::error::OwuiError;
use crate::resources::send_json;
use crate::transport::{
    encode_path_segment, validate_uuid, HttpMethod, Transport, TransportRequest,
};

/// Client for the `prompts` domain.
#[derive(Clone)]
pub struct PromptsResource {
    pub(super) transport: Arc<dyn Transport>,
    pub(super) auth: AuthSource,
}

impl PromptsResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// List the caller's prompts (`GET /api/v1/prompts/`).
    ///
    /// # Errors
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn list(&self) -> Result<Vec<PromptModel>, OwuiError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/prompts/", self.auth.clone()),
        )
        .await
    }

    /// Create a prompt (`POST /api/v1/prompts/create`).
    ///
    /// # Errors
    /// [`OwuiError::Http`] (400 empty command, 409 command taken),
    /// [`OwuiError::Network`], [`OwuiError::Decode`].
    pub async fn create(&self, form: PromptForm) -> Result<PromptModel, OwuiError> {
        let body = serde_json::to_value(&form).map_err(|e| OwuiError::Decode(e.to_string()))?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post("/api/v1/prompts/create", self.auth.clone(), body),
        )
        .await
    }

    /// Fetch one prompt (`GET /api/v1/prompts/id/{prompt_id}`).
    ///
    /// # Errors
    /// [`OwuiError::Http`] (404 unknown or not owned),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn get(&self, prompt_id: &str) -> Result<PromptAccessResponse, OwuiError> {
        validate_uuid(prompt_id)?;
        let path = format!("/api/v1/prompts/id/{}", encode_path_segment(prompt_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Update a prompt (`POST /api/v1/prompts/id/{prompt_id}/update`).
    ///
    /// # Errors
    /// [`OwuiError::Http`] (400 empty/invalid, 404 not found, 409 command
    /// taken), [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn update(
        &self,
        prompt_id: &str,
        form: PromptForm,
    ) -> Result<PromptModel, OwuiError> {
        validate_uuid(prompt_id)?;
        let path = format!(
            "/api/v1/prompts/id/{}/update",
            encode_path_segment(prompt_id)
        );
        let body = serde_json::to_value(&form).map_err(|e| OwuiError::Decode(e.to_string()))?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    /// Update prompt metadata only (`POST /api/v1/prompts/id/{prompt_id}/update/meta`).
    ///
    /// # Errors
    /// [`OwuiError::Http`] (400 / 404 / 409),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn update_meta(
        &self,
        prompt_id: &str,
        form: PromptMetaForm,
    ) -> Result<PromptModel, OwuiError> {
        validate_uuid(prompt_id)?;
        let path = format!(
            "/api/v1/prompts/id/{}/update/meta",
            encode_path_segment(prompt_id)
        );
        let body = serde_json::to_value(&form).map_err(|e| OwuiError::Decode(e.to_string()))?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    /// Pin a history entry as the production version
    /// (`POST /api/v1/prompts/id/{prompt_id}/update/version`).
    ///
    /// # Errors
    /// [`OwuiError::Http`] (400 version not found, 404 prompt not found),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for non-UUID ids.
    pub async fn set_version(
        &self,
        prompt_id: &str,
        version_id: &str,
    ) -> Result<PromptModel, OwuiError> {
        validate_uuid(prompt_id)?;
        let path = format!(
            "/api/v1/prompts/id/{}/update/version",
            encode_path_segment(prompt_id)
        );
        let body = serde_json::to_value(PromptVersionForm {
            version_id: version_id.to_owned(),
        })
        .map_err(|e| OwuiError::Decode(e.to_string()))?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    /// Toggle `is_active` on a prompt (`POST /api/v1/prompts/id/{prompt_id}/toggle`).
    ///
    /// # Errors
    /// [`OwuiError::Http`] (404 not found),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn toggle(&self, prompt_id: &str) -> Result<PromptModel, OwuiError> {
        validate_uuid(prompt_id)?;
        let path = format!(
            "/api/v1/prompts/id/{}/toggle",
            encode_path_segment(prompt_id)
        );
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), serde_json::Value::Null),
        )
        .await
    }

    /// Delete a prompt (`DELETE /api/v1/prompts/id/{prompt_id}/delete`).
    ///
    /// # Errors
    /// [`OwuiError::Http`] (404 not found),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn delete(&self, prompt_id: &str) -> Result<bool, OwuiError> {
        validate_uuid(prompt_id)?;
        let path = format!(
            "/api/v1/prompts/id/{}/delete",
            encode_path_segment(prompt_id)
        );
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(HttpMethod::Delete, path, self.auth.clone()),
        )
        .await
    }

    /// List history entries for a prompt
    /// (`GET /api/v1/prompts/id/{prompt_id}/history`).
    ///
    /// `page` is 0-indexed; omit for page 0.
    ///
    /// # Errors
    /// [`OwuiError::Http`] (404 not found),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn list_history(
        &self,
        prompt_id: &str,
        page: Option<i64>,
    ) -> Result<Vec<PromptHistoryResponse>, OwuiError> {
        validate_uuid(prompt_id)?;
        let path = format!(
            "/api/v1/prompts/id/{}/history",
            encode_path_segment(prompt_id)
        );
        let mut req = TransportRequest::get(path, self.auth.clone());
        if let Some(p) = page {
            req = req.with_query("page", p.to_string());
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Fetch one history entry
    /// (`GET /api/v1/prompts/id/{prompt_id}/history/{history_id}`).
    ///
    /// # Errors
    /// [`OwuiError::Http`] (404 not found),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for non-UUID ids.
    pub async fn get_history_entry(
        &self,
        prompt_id: &str,
        history_id: &str,
    ) -> Result<PromptHistoryModel, OwuiError> {
        validate_uuid(prompt_id)?;
        validate_uuid(history_id)?;
        let path = format!(
            "/api/v1/prompts/id/{}/history/{}",
            encode_path_segment(prompt_id),
            encode_path_segment(history_id)
        );
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Delete one history entry
    /// (`DELETE /api/v1/prompts/id/{prompt_id}/history/{history_id}`).
    ///
    /// # Errors
    /// [`OwuiError::Http`] (400 active version, 404 not found),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for non-UUID ids.
    pub async fn delete_history_entry(
        &self,
        prompt_id: &str,
        history_id: &str,
    ) -> Result<bool, OwuiError> {
        validate_uuid(prompt_id)?;
        validate_uuid(history_id)?;
        let path = format!(
            "/api/v1/prompts/id/{}/history/{}",
            encode_path_segment(prompt_id),
            encode_path_segment(history_id)
        );
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(HttpMethod::Delete, path, self.auth.clone()),
        )
        .await
    }
}
