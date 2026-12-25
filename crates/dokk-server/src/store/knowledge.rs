#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::collections::HashMap;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::access_grants::{AccessGrantRecord, AccessGrantStore};

/// One row of `knowledge` (migration 0001). Vendor `KnowledgeModel`
/// timestamps are Unix SECONDS (`models/knowledge.py:83-97`).
#[derive(Debug, Clone, PartialEq)]
pub struct KnowledgeRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub description: String,
    pub meta: Option<Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// One row of `knowledge_directories` (vendor `KnowledgeDirectoryModel`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeDirectoryRecord {
    pub id: Uuid,
    pub knowledge_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub name: String,
    pub user_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// One row of `knowledge_files`: a file linked into a knowledge base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeFileLink {
    pub id: Uuid,
    pub knowledge_id: Uuid,
    pub file_id: Uuid,
    pub directory_id: Option<Uuid>,
    pub user_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Effective grant permission the search filter applies
/// (`models/access_grants.py:805-825`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnowledgePermission {
    Read,
    Write,
    /// Read grant present, write grant absent, not owner (`:827-860`).
    ReadOnly,
}

/// Caller identity for visibility checks. `bypass` mirrors the vendor default
/// `BYPASS_ADMIN_ACCESS_CONTROL=true` (`config.py:2254-2260`): admins skip the
/// owner-or-grant restriction.
#[derive(Debug, Clone)]
pub struct KnowledgeScope {
    pub user_id: Uuid,
    pub group_ids: Vec<Uuid>,
    pub bypass: bool,
}

/// Whitelisted search parameters (`routers/knowledge.py:243-317`).
#[derive(Debug, Clone, Default)]
pub struct KnowledgeFilter {
    pub query: Option<String>,
    /// Owners whose name/email match `query` (resolved by the handler against `UserStore`).
    pub owner_match_ids: Vec<Uuid>,
    pub view_option: Option<String>,
    pub source: Option<String>,
    pub owner_ids: Vec<Uuid>,
    pub permission: Option<KnowledgePermission>,
    pub order_by: Option<String>,
    pub direction: Option<String>,
}

#[derive(Debug, Clone)]
pub struct KnowledgeListQuery {
    pub scope: KnowledgeScope,
    pub filter: KnowledgeFilter,
    pub skip: i64,
    pub limit: i64,
}

/// A knowledge base plus its file-link count (vendor `KnowledgeUserModel.file_count`).
#[derive(Debug, Clone, PartialEq)]
pub struct KnowledgeListItem {
    pub knowledge: KnowledgeRecord,
    pub file_count: i64,
}

/// Result of deleting a directory subtree. With `move_files = false` the
/// contained links are removed and their file ids returned
/// (`routers/knowledge.py:2504-2551`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DirectoryDeleteOutcome {
    pub deleted: bool,
    pub file_ids: Vec<Uuid>,
}

/// Grant row matches the caller scope for `permission` (`read`/`write`;
/// `models/access_grants.py:784-803`). Dokk honors both `user '*'` and
/// `anyone '*'` public reads: the vendor normalizer accepts `anyone`
/// (`:168-181`) but its grant expression only matches `user`.
#[must_use]
pub fn grant_matches(grant: &AccessGrantRecord, scope: &KnowledgeScope, permission: &str) -> bool {
    if grant.resource_type != "knowledge" || grant.permission != permission {
        return false;
    }
    let me = scope.user_id.to_string();
    match grant.principal_type.as_str() {
        "user" => grant.principal_id == "*" || grant.principal_id == me,
        "group" => scope
            .group_ids
            .iter()
            .any(|g| g.to_string() == grant.principal_id),
        "anyone" => grant.principal_id == "*" && permission == "read",
        _ => false,
    }
}

#[must_use]
pub fn grants_allow(
    grants: &[AccessGrantRecord],
    scope: &KnowledgeScope,
    permission: &str,
) -> bool {
    grants.iter().any(|g| grant_matches(g, scope, permission))
}

#[must_use]
pub fn has_read_access(
    knowledge: &KnowledgeRecord,
    grants: &[AccessGrantRecord],
    scope: &KnowledgeScope,
) -> bool {
    scope.bypass || knowledge.user_id == scope.user_id || grants_allow(grants, scope, "read")
}

#[must_use]
pub fn has_write_access(
    knowledge: &KnowledgeRecord,
    grants: &[AccessGrantRecord],
    scope: &KnowledgeScope,
) -> bool {
    scope.bypass || knowledge.user_id == scope.user_id || grants_allow(grants, scope, "write")
}

/// Async visibility check for one knowledge base against the grant store.
pub async fn visible_for(
    grants: &dyn AccessGrantStore,
    knowledge: &KnowledgeRecord,
    scope: &KnowledgeScope,
    permission: Option<KnowledgePermission>,
) -> Result<bool, ServerError> {
    let permission = permission.unwrap_or(KnowledgePermission::Read);
    if permission == KnowledgePermission::ReadOnly && scope.bypass {
        return Ok(false);
    }
    if permission != KnowledgePermission::ReadOnly && scope.bypass {
        return Ok(true);
    }
    let owner = knowledge.user_id == scope.user_id;
    let rows = grants.list_grants("knowledge", knowledge.id).await?;
    Ok(match permission {
        KnowledgePermission::Read => owner || grants_allow(&rows, scope, "read"),
        KnowledgePermission::Write => owner || grants_allow(&rows, scope, "write"),
        KnowledgePermission::ReadOnly => {
            !owner && grants_allow(&rows, scope, "read") && !grants_allow(&rows, scope, "write")
        }
    })
}

/// In-memory equivalent of the Postgres filter clauses
/// (`routers/knowledge.py:243-317`, `models/knowledge.py:285-391`).
#[must_use]
pub fn matches_filter(
    k: &KnowledgeRecord,
    scope: &KnowledgeScope,
    filter: &KnowledgeFilter,
) -> bool {
    if let Some(q) = filter.query.as_deref() {
        let q = q.to_lowercase();
        let hit = k.name.to_lowercase().contains(&q)
            || k.description.to_lowercase().contains(&q)
            || filter.owner_match_ids.contains(&k.user_id);
        if !hit {
            return false;
        }
    }
    match filter.view_option.as_deref() {
        Some("created") if k.user_id != scope.user_id => return false,
        Some("shared") if k.user_id == scope.user_id => return false,
        _ => {}
    }
    let external = k
        .meta
        .as_ref()
        .and_then(|m| m.get("source"))
        .and_then(Value::as_str)
        == Some("external");
    match filter.source.as_deref() {
        Some("external") if !external => return false,
        Some("local") if external => return false,
        _ => {}
    }
    filter.owner_ids.is_empty() || filter.owner_ids.contains(&k.user_id)
}

#[must_use]
pub fn page_bounds(skip: i64, limit: i64) -> (usize, usize) {
    (
        usize::try_from(skip.max(0)).unwrap_or(0),
        usize::try_from(limit.max(0)).unwrap_or(0),
    )
}

#[async_trait]
pub trait KnowledgeStore: Send + Sync {
    async fn get_knowledge(&self, id: Uuid) -> Result<Option<KnowledgeRecord>, ServerError>;
    async fn create_knowledge(
        &self,
        record: KnowledgeRecord,
    ) -> Result<KnowledgeRecord, ServerError>;
    /// `meta`: `None` leaves the stored meta untouched.
    async fn update_knowledge(
        &self,
        id: Uuid,
        name: &str,
        description: &str,
        meta: Option<Value>,
    ) -> Result<Option<KnowledgeRecord>, ServerError>;
    async fn touch_knowledge(&self, id: Uuid) -> Result<(), ServerError>;
    async fn delete_knowledge(&self, id: Uuid) -> Result<bool, ServerError>;
    /// Visible, filtered page plus the unpaginated total.
    async fn search_knowledge(
        &self,
        query: KnowledgeListQuery,
    ) -> Result<(Vec<KnowledgeListItem>, i64), ServerError>;
    /// Distinct visible owner ids (vendor `get_owners`, `models/knowledge.py:1257-1273`).
    async fn list_owner_ids(&self, scope: &KnowledgeScope) -> Result<Vec<Uuid>, ServerError>;
    async fn count_files(&self, knowledge_id: Uuid) -> Result<i64, ServerError>;

    /// Insert a file link; `None` when the file is already linked.
    async fn add_file_link(
        &self,
        link: KnowledgeFileLink,
    ) -> Result<Option<KnowledgeFileLink>, ServerError>;
    async fn get_file_link(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
    ) -> Result<Option<KnowledgeFileLink>, ServerError>;
    async fn remove_file_link(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
    ) -> Result<bool, ServerError>;
    async fn list_file_links(
        &self,
        knowledge_id: Uuid,
    ) -> Result<Vec<KnowledgeFileLink>, ServerError>;
    async fn list_file_links_for(
        &self,
        knowledge_ids: &[Uuid],
    ) -> Result<Vec<KnowledgeFileLink>, ServerError>;
    async fn remove_all_file_links(&self, knowledge_id: Uuid) -> Result<u64, ServerError>;
    async fn set_file_directory(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
        directory_id: Option<Uuid>,
    ) -> Result<bool, ServerError>;

    async fn get_directory(
        &self,
        id: Uuid,
    ) -> Result<Option<KnowledgeDirectoryRecord>, ServerError>;
    /// `None` when a directory with the same name exists at the same level.
    async fn create_directory(
        &self,
        record: KnowledgeDirectoryRecord,
    ) -> Result<Option<KnowledgeDirectoryRecord>, ServerError>;
    async fn list_directories(
        &self,
        knowledge_id: Uuid,
    ) -> Result<Vec<KnowledgeDirectoryRecord>, ServerError>;
    /// `parent_id`: `None` = leave parent, `Some(None)` = root, `Some(Some(id))` =
    /// move under it. `None` result on missing row, name conflict, or cycle.
    async fn update_directory(
        &self,
        id: Uuid,
        name: Option<&str>,
        parent_id: Option<Option<Uuid>>,
    ) -> Result<Option<KnowledgeDirectoryRecord>, ServerError>;
    async fn delete_directory(
        &self,
        knowledge_id: Uuid,
        dir_id: Uuid,
        move_files: bool,
    ) -> Result<DirectoryDeleteOutcome, ServerError>;
    async fn delete_all_directories(&self, knowledge_id: Uuid) -> Result<u64, ServerError>;
}

#[must_use]
pub(crate) fn parent_chain_contains(
    dirs: &HashMap<Uuid, KnowledgeDirectoryRecord>,
    start: Option<Uuid>,
    needle: Uuid,
) -> bool {
    let mut current = start;
    let mut seen = Vec::new();
    while let Some(id) = current {
        if id == needle || seen.contains(&id) {
            return true;
        }
        seen.push(id);
        current = dirs.get(&id).and_then(|d| d.parent_id);
    }
    false
}
