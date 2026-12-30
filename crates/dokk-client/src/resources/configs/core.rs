//! `ConfigsResource` — REST client for the configs domain.

use std::sync::Arc;

use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::resources::send_json;
use crate::transport::{encode_path_segment, Transport, TransportRequest};

use super::types::{
    ConfigAppResponse, ConfigBanner, ConfigCodeInterpreterForm, ConfigConnectionsForm,
    ConfigImportForm, ConfigModelsDefaults, ConfigModelsForm, ConfigSetBannersForm,
    ConfigSetSuggestionsForm, ConfigSubagentsForm, ConfigSuggestionsResponse, ConfigValueMap,
    ConfigVisibilityForm,
};

/// Client for the `configs` domain, bound to a transport + credential by
/// [`crate::DokkClient::configs`].
#[derive(Clone)]
pub struct ConfigsResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl ConfigsResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// Boot config (`GET /api/config`). Unauthenticated; optional bearer adds
    /// the verified block.
    /// # Errors
    /// Http error; network or decode failure.
    pub async fn get_app_config(&self) -> Result<ConfigAppResponse, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/config", self.auth.clone()),
        )
        .await
    }

    /// Dump the full config table (`GET /api/v1/configs/export`). Admin only.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn export(&self) -> Result<ConfigValueMap, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/configs/export", self.auth.clone()),
        )
        .await
    }

    /// Upsert a config dict, then return the full table
    /// (`POST /api/v1/configs/import`). Admin only.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn import_config(
        &self,
        form: ConfigImportForm,
    ) -> Result<ConfigValueMap, DokkClientError> {
        let body =
            serde_json::to_value(&form).map_err(|e| DokkClientError::Decode(e.to_string()))?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post("/api/v1/configs/import", self.auth.clone(), body),
        )
        .await
    }

    /// All config keys under a dotted namespace prefix
    /// (`GET /api/v1/configs/namespace/{namespace}`). Admin only.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn get_namespace(&self, namespace: &str) -> Result<ConfigValueMap, DokkClientError> {
        let path = format!(
            "/api/v1/configs/namespace/{}",
            encode_path_segment(namespace)
        );
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Store the UI section visibility map
    /// (`POST /api/v1/configs/interface/visibility`). Admin only.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn set_interface_visibility(
        &self,
        form: ConfigVisibilityForm,
    ) -> Result<ConfigVisibilityForm, DokkClientError> {
        let body =
            serde_json::to_value(&form).map_err(|e| DokkClientError::Decode(e.to_string()))?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(
                "/api/v1/configs/interface/visibility",
                self.auth.clone(),
                body,
            ),
        )
        .await
    }

    /// Read connections config (`GET /api/v1/configs/connections`). Admin only.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn get_connections(&self) -> Result<ConfigConnectionsForm, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/configs/connections", self.auth.clone()),
        )
        .await
    }

    /// Update connections config (`POST /api/v1/configs/connections`). Admin only.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn set_connections(
        &self,
        form: ConfigConnectionsForm,
    ) -> Result<ConfigConnectionsForm, DokkClientError> {
        let body =
            serde_json::to_value(&form).map_err(|e| DokkClientError::Decode(e.to_string()))?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post("/api/v1/configs/connections", self.auth.clone(), body),
        )
        .await
    }

    /// Read code execution config (`GET /api/v1/configs/code_execution`). Admin only.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn get_code_execution(&self) -> Result<ConfigCodeInterpreterForm, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/configs/code_execution", self.auth.clone()),
        )
        .await
    }

    /// Update code execution config (`POST /api/v1/configs/code_execution`). Admin only.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn set_code_execution(
        &self,
        form: ConfigCodeInterpreterForm,
    ) -> Result<ConfigCodeInterpreterForm, DokkClientError> {
        let body =
            serde_json::to_value(&form).map_err(|e| DokkClientError::Decode(e.to_string()))?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post("/api/v1/configs/code_execution", self.auth.clone(), body),
        )
        .await
    }

    /// Read models config (`GET /api/v1/configs/models`). Admin only.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn get_models(&self) -> Result<ConfigModelsForm, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/configs/models", self.auth.clone()),
        )
        .await
    }

    /// Update models config (`POST /api/v1/configs/models`). Admin only.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn set_models(
        &self,
        form: ConfigModelsForm,
    ) -> Result<ConfigModelsForm, DokkClientError> {
        let body =
            serde_json::to_value(&form).map_err(|e| DokkClientError::Decode(e.to_string()))?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post("/api/v1/configs/models", self.auth.clone(), body),
        )
        .await
    }

    /// Model defaults for use in completions (`GET /api/v1/configs/models/defaults`).
    /// Any verified user.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn get_models_defaults(&self) -> Result<ConfigModelsDefaults, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/configs/models/defaults", self.auth.clone()),
        )
        .await
    }

    /// Read subagents config (`GET /api/v1/configs/subagents`). Admin only.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn get_subagents(&self) -> Result<ConfigSubagentsForm, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/configs/subagents", self.auth.clone()),
        )
        .await
    }

    /// Update subagents config (`POST /api/v1/configs/subagents`). Admin only.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn set_subagents(
        &self,
        form: ConfigSubagentsForm,
    ) -> Result<ConfigSubagentsForm, DokkClientError> {
        let body =
            serde_json::to_value(&form).map_err(|e| DokkClientError::Decode(e.to_string()))?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post("/api/v1/configs/subagents", self.auth.clone(), body),
        )
        .await
    }

    /// Store default prompt suggestions (`POST /api/v1/configs/suggestions`). Admin only.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn set_suggestions(
        &self,
        form: ConfigSetSuggestionsForm,
    ) -> Result<ConfigSuggestionsResponse, DokkClientError> {
        let body =
            serde_json::to_value(&form).map_err(|e| DokkClientError::Decode(e.to_string()))?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post("/api/v1/configs/suggestions", self.auth.clone(), body),
        )
        .await
    }

    /// Read the banner list (`GET /api/v1/configs/banners`). Any verified user.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn get_banners(&self) -> Result<Vec<ConfigBanner>, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/configs/banners", self.auth.clone()),
        )
        .await
    }

    /// Replace the banner list (`POST /api/v1/configs/banners`). Admin only.
    /// # Errors
    /// 403 non-admin; network or decode failure.
    pub async fn set_banners(
        &self,
        form: ConfigSetBannersForm,
    ) -> Result<Vec<ConfigBanner>, DokkClientError> {
        let body =
            serde_json::to_value(&form).map_err(|e| DokkClientError::Decode(e.to_string()))?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post("/api/v1/configs/banners", self.auth.clone(), body),
        )
        .await
    }
}
