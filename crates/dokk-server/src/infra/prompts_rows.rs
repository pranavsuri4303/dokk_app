#![allow(missing_docs)]
use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use crate::store::{PromptHistoryRecord, PromptRecord};

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct PromptRow {
    pub(crate) id: Uuid,
    pub(crate) user_id: Uuid,
    pub(crate) command: String,
    pub(crate) name: Option<String>,
    pub(crate) content: String,
    pub(crate) data: Option<Value>,
    pub(crate) meta: Option<Value>,
    pub(crate) is_active: bool,
    pub(crate) version_id: Option<Uuid>,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) updated_at: DateTime<Utc>,
}

impl From<PromptRow> for PromptRecord {
    fn from(r: PromptRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            command: r.command,
            name: r.name.unwrap_or_default(),
            content: r.content,
            data: r.data.unwrap_or_else(|| serde_json::json!({})),
            meta: r.meta.unwrap_or_else(|| serde_json::json!({})),
            is_active: r.is_active,
            version_id: r.version_id,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct PromptHistoryRow {
    pub(crate) id: Uuid,
    pub(crate) prompt_id: Uuid,
    pub(crate) parent_id: Option<Uuid>,
    pub(crate) snapshot: Value,
    pub(crate) user_id: Uuid,
    pub(crate) commit_message: Option<String>,
    pub(crate) created_at: DateTime<Utc>,
}

impl From<PromptHistoryRow> for PromptHistoryRecord {
    fn from(r: PromptHistoryRow) -> Self {
        Self {
            id: r.id,
            prompt_id: r.prompt_id,
            parent_id: r.parent_id,
            snapshot: r.snapshot,
            user_id: r.user_id,
            commit_message: r.commit_message,
            created_at: r.created_at,
        }
    }
}
