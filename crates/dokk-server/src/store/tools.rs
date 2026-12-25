#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub struct ToolServerRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub url: String,
    pub config: Option<Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Patch for [`ToolServerStore::update_tool_server`]: `None` fields stay as stored.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ToolServerPatch {
    pub name: Option<String>,
    pub url: Option<String>,
    pub config: Option<Value>,
}

#[async_trait]
pub trait ToolServerStore: Send + Sync {
    async fn list_tool_servers(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<ToolServerRecord>, crate::error::ServerError>;
    async fn get_tool_server(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<ToolServerRecord>, crate::error::ServerError>;
    async fn create_tool_server(
        &self,
        record: ToolServerRecord,
    ) -> Result<ToolServerRecord, crate::error::ServerError>;
    async fn update_tool_server(
        &self,
        id: Uuid,
        user_id: Uuid,
        patch: ToolServerPatch,
    ) -> Result<ToolServerRecord, crate::error::ServerError>;
    async fn delete_tool_server(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<bool, crate::error::ServerError>;
}
