//! Wire types for the models domain.
//! Contract slice: `docs/api/domains/models.json`.

#![allow(missing_docs)]

use serde::{Deserialize, Serialize};

/// Path to the model catalog.
pub const MODELS_PATH: &str = "/api/v1/models";

/// Path to the model-detail query-param route (`?id=...`).
pub const MODEL_DETAIL_PATH: &str = "/api/v1/models/model";

/// Nested `info` payload of a vendor model dict.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInfo {
    #[serde(default)]
    pub base_model_id: Option<String>,
    #[serde(default)]
    pub meta: Option<serde_json::Value>,
    #[serde(default)]
    pub params: Option<serde_json::Value>,
}

/// A model served by rocket-server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DokkClientModel {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub owned_by: Option<String>,
    #[serde(default)]
    pub object: Option<String>,
    #[serde(default)]
    pub created: Option<i64>,
    #[serde(default)]
    pub info: Option<ModelInfo>,
}

impl DokkClientModel {
    /// Display name, fallback to id.
    #[must_use]
    pub fn display(&self) -> &str {
        if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        }
    }

    /// Underlying base model id from the nested `info` object.
    #[must_use]
    pub fn base_model_id(&self) -> Option<&str> {
        self.info
            .as_ref()
            .and_then(|info| info.base_model_id.as_deref())
    }
}

/// Access grant row attached to a workspace model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DokkClientAccessGrant {
    pub id: String,
    pub resource_type: String,
    pub resource_id: String,
    pub principal_type: String,
    pub principal_id: String,
    pub permission: String,
    /// Unix SECONDS.
    pub created_at: i64,
}

/// Nestable user object in model detail responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DokkClientModelUser {
    pub id: String,
    pub name: String,
    pub role: String,
    #[serde(default)]
    pub email: Option<String>,
}

/// Full workspace model record from `GET /api/v1/models/model?id=<id>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DokkClientModelDetail {
    #[serde(default)]
    pub version_id: Option<String>,
    pub id: String,
    pub user_id: String,
    #[serde(default)]
    pub base_model_id: Option<String>,
    pub name: String,
    pub params: serde_json::Value,
    pub meta: serde_json::Value,
    #[serde(default)]
    pub access_grants: Vec<DokkClientAccessGrant>,
    #[serde(default)]
    pub is_active: bool,
    pub updated_at: i64,
    pub created_at: i64,
    #[serde(default)]
    pub user: Option<DokkClientModelUser>,
    #[serde(default)]
    pub write_access: Option<bool>,
}

/// Vendor `JSONResponse({'data': models})` wrapper.
#[derive(Debug, Deserialize)]
pub(crate) struct ModelsListResponse {
    #[serde(default)]
    pub(crate) data: Vec<DokkClientModel>,
}
