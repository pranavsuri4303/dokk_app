//! Workspace registry port (Wave 2): project → environment → ordered dirs.
#![allow(missing_docs, clippy::missing_errors_doc)]

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::error::ServerError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceResourceRecord {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub path: String,
    pub is_main: bool,
    pub position: i32,
}

#[async_trait]
pub trait WorkspaceStore: Send + Sync {
    /// Workspaces in durable registry order (newest first), each with its ordered resources.
    async fn list(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<(WorkspaceRecord, Vec<WorkspaceResourceRecord>)>, ServerError>;

    async fn get(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<(WorkspaceRecord, Vec<WorkspaceResourceRecord>)>, ServerError>;

    /// Insert a workspace and its ordered resources; the first resource is main.
    async fn create(
        &self,
        record: WorkspaceRecord,
        resources: Vec<WorkspaceResourceRecord>,
    ) -> Result<(WorkspaceRecord, Vec<WorkspaceResourceRecord>), ServerError>;

    async fn rename(
        &self,
        id: Uuid,
        user_id: Uuid,
        title: &str,
    ) -> Result<Option<WorkspaceRecord>, ServerError>;

    async fn delete(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError>;

    /// Replace the complete ordered resource list; the first resource becomes main.
    async fn set_resources(
        &self,
        id: Uuid,
        user_id: Uuid,
        resources: Vec<WorkspaceResourceRecord>,
    ) -> Result<Option<(WorkspaceRecord, Vec<WorkspaceResourceRecord>)>, ServerError>;
}
