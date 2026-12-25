//! Wire types for the `prompts` domain.
//!
//! All timestamps are Unix **seconds**: `created_at` / `updated_at` are
//! written via `chrono::Utc::now().timestamp()` in `crates/dokk-server`.

use serde::{Deserialize, Serialize};

/// A prompt row — vendor `PromptModel` and Dokk `PromptResponse`.
///
/// `created_at` / `updated_at` are Unix **seconds**.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct PromptModel {
    #[serde(default)]
    pub id: Option<String>,
    pub command: String,
    pub user_id: String,
    pub name: String,
    pub content: String,
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    #[serde(default)]
    pub meta: Option<serde_json::Value>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub is_active: Option<bool>,
    #[serde(default)]
    pub version_id: Option<String>,
    /// Unix **seconds**.
    #[serde(default)]
    pub created_at: Option<i64>,
    /// Unix **seconds**.
    #[serde(default)]
    pub updated_at: Option<i64>,
    #[serde(default)]
    pub access_grants: Vec<serde_json::Value>,
}

/// `GET /api/v1/prompts/id/{prompt_id}` — `PromptModel` + `user` + `write_access`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct PromptAccessResponse {
    #[serde(flatten)]
    pub prompt: PromptModel,
    #[serde(default)]
    pub user: Option<serde_json::Value>,
    #[serde(default)]
    pub write_access: Option<bool>,
}

/// Body for `POST /api/v1/prompts/create` and `POST …/update`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct PromptForm {
    pub command: String,
    pub name: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_grants: Option<Vec<serde_json::Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit_message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_production: Option<bool>,
}

/// Body for `POST …/update/meta`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct PromptMetaForm {
    pub name: String,
    pub command: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
}

/// Body for `POST …/update/version`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct PromptVersionForm {
    pub version_id: String,
}

/// One history entry — vendor `PromptHistoryModel`.
///
/// `created_at` is Unix **seconds**.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct PromptHistoryModel {
    pub id: String,
    pub prompt_id: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    pub snapshot: serde_json::Value,
    pub user_id: String,
    #[serde(default)]
    pub commit_message: Option<String>,
    /// Unix **seconds**.
    pub created_at: i64,
}

/// `GET …/history` element — `PromptHistoryModel` + enriched `user`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct PromptHistoryResponse {
    #[serde(flatten)]
    pub entry: PromptHistoryModel,
    #[serde(default)]
    pub user: Option<serde_json::Value>,
}
