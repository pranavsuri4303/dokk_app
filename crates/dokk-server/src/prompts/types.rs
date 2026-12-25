#![allow(missing_docs, clippy::doc_markdown)]
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::store::{PromptHistoryRecord, PromptRecord};

#[derive(Debug, Deserialize)]
pub struct PromptForm {
    pub command: String,
    pub name: String,
    pub content: String,
    #[serde(default)]
    pub data: Option<Value>,
    #[serde(default)]
    pub meta: Option<Value>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub access_grants: Option<Vec<Value>>,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub commit_message: Option<String>,
    #[serde(default)]
    pub is_production: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct PromptMetadataForm {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct PromptVersionUpdateForm {
    pub version_id: String,
}

#[derive(Debug, Deserialize, Default)]
pub struct HistoryQuery {
    #[serde(default)]
    pub page: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct PromptResponse {
    pub id: String,
    pub command: String,
    pub user_id: String,
    pub name: String,
    pub content: String,
    pub data: Value,
    pub meta: Value,
    pub tags: Vec<String>,
    pub is_active: bool,
    pub version_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub access_grants: Vec<Value>,
}

impl From<&PromptRecord> for PromptResponse {
    fn from(r: &PromptRecord) -> Self {
        Self {
            id: r.id.to_string(),
            command: r.command.clone(),
            user_id: r.user_id.to_string(),
            name: r.name.clone(),
            content: r.content.clone(),
            data: r.data.clone(),
            meta: r.meta.clone(),
            tags: Vec::new(),
            is_active: r.is_active,
            version_id: r.version_id.map(|v| v.to_string()),
            created_at: r.created_at.timestamp(),
            updated_at: r.updated_at.timestamp(),
            access_grants: Vec::new(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PromptAccessResponse {
    #[serde(flatten)]
    pub prompt: PromptResponse,
    pub user: Option<Value>,
    pub write_access: bool,
}

impl From<&PromptRecord> for PromptAccessResponse {
    fn from(r: &PromptRecord) -> Self {
        Self {
            prompt: PromptResponse::from(r),
            user: None,
            write_access: true,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PromptHistoryModel {
    pub id: String,
    pub prompt_id: String,
    pub parent_id: Option<String>,
    pub snapshot: Value,
    pub user_id: String,
    pub commit_message: Option<String>,
    pub created_at: i64,
}

impl From<&PromptHistoryRecord> for PromptHistoryModel {
    fn from(r: &PromptHistoryRecord) -> Self {
        Self {
            id: r.id.to_string(),
            prompt_id: r.prompt_id.to_string(),
            parent_id: r.parent_id.map(|p| p.to_string()),
            snapshot: r.snapshot.clone(),
            user_id: r.user_id.to_string(),
            commit_message: r.commit_message.clone(),
            created_at: r.created_at.timestamp(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PromptHistoryResponse {
    #[serde(flatten)]
    pub entry: PromptHistoryModel,
    pub user: Option<Value>,
}

impl From<&PromptHistoryRecord> for PromptHistoryResponse {
    fn from(r: &PromptHistoryRecord) -> Self {
        Self {
            entry: PromptHistoryModel::from(r),
            user: None,
        }
    }
}

/// Version snapshot map written into `prompt_history.snapshot`.
#[must_use]
pub fn snapshot(
    name: &str,
    content: &str,
    command: &str,
    data: &Value,
    meta: &Value,
    tags: &[String],
) -> Value {
    serde_json::json!({
        "name": name,
        "content": content,
        "command": command,
        "data": data,
        "meta": meta,
        "tags": tags,
        "access_grants": [],
    })
}
