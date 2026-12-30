//! Managed MCP fleet port (Wave 2). One row per server over two transports
//! (stdio + streamable-HTTP). Execution is server-owned (R8): this port only
//! persists config; the live client and `mcp__<server>__<tool>` registration
//! land in a later lane.
#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use crate::error::ServerError;

/// A persisted managed MCP server row (table `mcp_servers`, migration 0006).
#[derive(Debug, Clone, PartialEq)]
pub struct McpServerRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    /// "stdio" | "streamable-http".
    pub transport: String,
    pub command: Option<String>,
    pub args: Option<Value>,
    pub env: Option<Value>,
    pub cwd: Option<String>,
    pub url: Option<String>,
    pub enabled: bool,
    pub config: Option<Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Patch for [`McpServerStore::update`]: `None` fields keep their stored value.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct McpServerPatch {
    pub name: Option<String>,
    pub transport: Option<String>,
    pub command: Option<String>,
    pub args: Option<Value>,
    pub env: Option<Value>,
    pub cwd: Option<String>,
    pub url: Option<String>,
    pub enabled: Option<bool>,
    pub config: Option<Value>,
}

#[async_trait]
pub trait McpServerStore: Send + Sync {
    async fn list(&self, user_id: Uuid) -> Result<Vec<McpServerRecord>, ServerError>;

    async fn get(&self, id: Uuid, user_id: Uuid) -> Result<Option<McpServerRecord>, ServerError>;

    async fn create(&self, record: McpServerRecord) -> Result<McpServerRecord, ServerError>;

    async fn update(
        &self,
        id: Uuid,
        user_id: Uuid,
        patch: McpServerPatch,
    ) -> Result<McpServerRecord, ServerError>;

    async fn delete(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError>;
}
