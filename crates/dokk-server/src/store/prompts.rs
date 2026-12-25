#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub struct PromptRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub command: String,
    pub name: String,
    pub content: String,
    pub data: Value,
    pub meta: Value,
    pub is_active: bool,
    pub version_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PromptHistoryRecord {
    pub id: Uuid,
    pub prompt_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub snapshot: Value,
    pub user_id: Uuid,
    pub commit_message: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[async_trait]
pub trait PromptStore: Send + Sync {
    async fn get_prompt(&self, id: Uuid)
        -> Result<Option<PromptRecord>, crate::error::ServerError>;
    async fn get_prompt_by_command(
        &self,
        user_id: Uuid,
        command: &str,
    ) -> Result<Option<PromptRecord>, crate::error::ServerError>;
    async fn list_prompts(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<PromptRecord>, crate::error::ServerError>;
    async fn create_prompt(
        &self,
        record: PromptRecord,
    ) -> Result<PromptRecord, crate::error::ServerError>;
    async fn save_prompt(
        &self,
        record: PromptRecord,
    ) -> Result<PromptRecord, crate::error::ServerError>;
    async fn delete_prompt(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<bool, crate::error::ServerError>;
    async fn create_history_entry(
        &self,
        entry: PromptHistoryRecord,
    ) -> Result<PromptHistoryRecord, crate::error::ServerError>;
    async fn get_history_entry(
        &self,
        id: Uuid,
    ) -> Result<Option<PromptHistoryRecord>, crate::error::ServerError>;
    async fn latest_history_entry(
        &self,
        prompt_id: Uuid,
    ) -> Result<Option<PromptHistoryRecord>, crate::error::ServerError>;
    async fn list_history(
        &self,
        prompt_id: Uuid,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<PromptHistoryRecord>, crate::error::ServerError>;
    async fn delete_history_entry(
        &self,
        id: Uuid,
        prompt_id: Uuid,
    ) -> Result<bool, crate::error::ServerError>;
}
