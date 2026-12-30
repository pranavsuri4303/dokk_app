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

/// Result of accounting a session to a workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionAttachOutcome {
    /// The workspace now accounts the session (or already did; attachment is idempotent).
    Attached,
    /// Another workspace already accounts the session; nothing was written.
    OwnedElsewhere(Uuid),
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

    /// Session ids accounted to a workspace, newest attachment first (prepended at attach).
    async fn list_session_ids(&self, workspace_id: Uuid) -> Result<Vec<Uuid>, ServerError>;

    /// Account a session to a workspace; idempotent for the same workspace, conflict
    /// when another workspace already accounts the session.
    async fn attach_session(
        &self,
        workspace_id: Uuid,
        session_id: Uuid,
    ) -> Result<SessionAttachOutcome, ServerError>;

    /// Remove a session from a workspace's account; true when an association was removed.
    async fn detach_session(
        &self,
        workspace_id: Uuid,
        session_id: Uuid,
    ) -> Result<bool, ServerError>;
}
