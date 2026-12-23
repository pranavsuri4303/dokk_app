//! Models domain: `GET /api/v1/models` (vendor `main.py` compatibility
//! route — no trailing slash).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::error::OwuiError;
use crate::resources::send_json;
use crate::transport::{Transport, TransportRequest};

/// Path to the model catalog (vendor `main.py` compatibility route
/// `GET /api/v1/models` — no trailing slash).
pub const MODELS_PATH: &str = "/api/v1/models";

/// Nested `info` payload of a vendor model dict (Workspace Models carry
/// `base_model_id`, `meta`, and `params` here; `utils/models.py:270-297`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInfo {
    /// Underlying base model id for Workspace Models.
    #[serde(default)]
    pub base_model_id: Option<String>,
    /// Model metadata blob.
    #[serde(default)]
    pub meta: Option<serde_json::Value>,
    /// Model generation params blob.
    #[serde(default)]
    pub params: Option<serde_json::Value>,
}

/// A model served by rocket-server (heavy + fast/subagent ids per CLAUDE.md).
///
/// Vendor-present top-level model dict fields (`utils/models.py`,
/// `functions.py:114-149`); `owned_by` is a real vendor field (`"openai"`,
/// `"ollama"`, `"router"`, ...), not an ignored extra.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwuiModel {
    /// Model id used in completion requests.
    pub id: String,
    /// Display name (`id` fallback when the server omits one).
    #[serde(default)]
    pub name: String,
    /// Owning backend provider (`"openai"`, `"ollama"`, ...).
    #[serde(default)]
    pub owned_by: Option<String>,
    /// Wire object marker (`"model"`).
    #[serde(default)]
    pub object: Option<String>,
    /// Creation timestamp (vendor `created`, Unix seconds).
    #[serde(default)]
    pub created: Option<i64>,
    /// Rich Workspace Model payload (vendor `info`), when present.
    #[serde(default)]
    pub info: Option<ModelInfo>,
}

impl OwuiModel {
    /// Display name, falling back to the id.
    #[must_use]
    pub fn display(&self) -> &str {
        if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        }
    }

    /// Underlying base model id from the nested `info` object, if any.
    #[must_use]
    pub fn base_model_id(&self) -> Option<&str> {
        self.info
            .as_ref()
            .and_then(|info| info.base_model_id.as_deref())
    }
}

/// Vendor `JSONResponse({'data': models})` wrapper for `GET /api/v1/models`
/// (`main.py:941`).
#[derive(Debug, Deserialize)]
struct ModelsListResponse {
    #[serde(default)]
    data: Vec<OwuiModel>,
}

/// Client for the models domain, bound to a transport + credential by
/// [`crate::OwuiClient::models`].
#[derive(Clone)]
pub struct ModelsResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl ModelsResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// List all models the server exposes to this credential.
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockTransport;
    use crate::transport::HttpMethod;
    use serde_json::json;

    #[tokio::test]
    async fn models_list_decodes_vendor_data_wrapper_and_model_fields() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            MODELS_PATH,
            200,
            json!({
                "data": [
                    {
                        "id": "qwen4-max",
                        "name": "Qwen4 Max",
                        "object": "model",
                        "created": 1_700_000_000_i64,
                        "owned_by": "openai",
                        "info": {
                            "id": "qwen4-max",
                            "base_model_id": "gpt-4",
                            "name": "Qwen4 Max",
                            "meta": { "description": null },
                            "params": { "temperature": 0.7 }
                        }
                    },
                    {
                        "id": "qwen3.8-flash",
                        "name": "qwen3.8-flash",
                        "object": "model",
                        "created": 0,
                        "owned_by": "ollama"
                    }
                ]
            }),
        );
        let models = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
            .list()
            .await
            .unwrap();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "qwen4-max");
        assert_eq!(models[0].owned_by.as_deref(), Some("openai"));
        assert_eq!(models[0].object.as_deref(), Some("model"));
        assert_eq!(models[0].created, Some(1_700_000_000));
        assert_eq!(models[0].base_model_id(), Some("gpt-4"));
        assert_eq!(models[1].display(), "qwen3.8-flash");
        assert_eq!(models[1].owned_by.as_deref(), Some("ollama"));
        assert_eq!(models[1].base_model_id(), None);
        assert_eq!(mock.call_count(), 1);
    }

    #[tokio::test]
    async fn models_list_requires_vendor_data_wrapper() {
        let mock = Arc::new(MockTransport::new());
        // A bare array is not what vendor GET /api/v1/models returns.
        mock.canned(
            HttpMethod::Get,
            MODELS_PATH,
            200,
            json!([{ "id": "qwen4-max", "name": "Qwen4 Max" }]),
        );
        let err = ModelsResource::new(mock, AuthSource::ApiKey("sk-x".into()))
            .list()
            .await
            .unwrap_err();
        assert!(matches!(err, OwuiError::Decode(_)), "{err:?}");
    }

    #[tokio::test]
    async fn http_error_propagates_from_resource() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            MODELS_PATH,
            401,
            json!({ "detail": "Not authenticated" }),
        );
        let err = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-bad".into()))
            .list()
            .await
            .unwrap_err();
        assert!(matches!(err, OwuiError::Http { status: 401, .. }));
        assert_eq!(mock.call_count(), 1);
    }
}
