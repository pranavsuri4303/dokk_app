#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// One row of the `groups` table (migration 0001 columns only).
#[derive(Debug, Clone, PartialEq)]
pub struct GroupRecord {
    pub id: Uuid,
    pub parent_group_id: Option<Uuid>,
    pub user_id: Uuid,
    pub name: String,
    pub description: String,
    pub permissions: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// A group plus its direct member count (vendor `GroupResponse`).
#[derive(Debug, Clone, PartialEq)]
pub struct GroupSummary {
    pub group: GroupRecord,
    pub member_count: i64,
}

/// Update payload. `parent_group_id`: `None` = keep, `Some(None)` = move to
/// root, `Some(Some(id))` = set parent (vendor `model_fields_set` tri-state).
#[derive(Debug, Clone)]
pub struct GroupUpdate {
    pub name: String,
    pub description: String,
    pub parent_group_id: Option<Option<Uuid>>,
    pub permissions: Option<serde_json::Value>,
}

#[async_trait]
pub trait GroupStore: Send + Sync {
    /// All groups when `member_id` is `None`; otherwise groups the user is an
    /// effective member of (direct or inherited through the parent chain).
    async fn list_groups(
        &self,
        member_id: Option<Uuid>,
    ) -> Result<Vec<GroupSummary>, crate::error::ServerError>;
    async fn get_group(&self, id: Uuid) -> Result<Option<GroupRecord>, crate::error::ServerError>;
    async fn create_group(
        &self,
        record: GroupRecord,
    ) -> Result<GroupRecord, crate::error::ServerError>;
    async fn update_group(
        &self,
        id: Uuid,
        update: GroupUpdate,
    ) -> Result<GroupRecord, crate::error::ServerError>;
    /// Delete a group, promoting its children to the deleted group's parent.
    async fn delete_group(&self, id: Uuid) -> Result<bool, crate::error::ServerError>;
    /// Direct member ids, insertion order.
    async fn list_member_ids(&self, group_id: Uuid)
        -> Result<Vec<Uuid>, crate::error::ServerError>;
    async fn add_members(
        &self,
        group_id: Uuid,
        user_ids: &[Uuid],
    ) -> Result<GroupRecord, crate::error::ServerError>;
    async fn remove_members(
        &self,
        group_id: Uuid,
        user_ids: &[Uuid],
    ) -> Result<GroupRecord, crate::error::ServerError>;
    async fn member_count(&self, group_id: Uuid) -> Result<i64, crate::error::ServerError>;
    /// Inclusive chain: the group itself plus all ancestors, cycle-safe.
    async fn ancestor_ids(&self, group_id: Uuid) -> Result<Vec<Uuid>, crate::error::ServerError>;
    /// Effective membership: direct member of the group or of any descendant.
    async fn user_is_member(
        &self,
        group_id: Uuid,
        user_id: Uuid,
    ) -> Result<bool, crate::error::ServerError>;
}
