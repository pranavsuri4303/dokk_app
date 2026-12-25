#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use std::collections::HashMap;

use chrono::Utc;
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::knowledge::embedder::default_embedder;
use crate::knowledge::retrieval::RetrievalService;
use crate::knowledge::types::KnowledgeMeta;
use crate::store::access_grants::{AccessGrantInput, AccessGrantRecord};
use crate::store::knowledge::{KnowledgeDirectoryRecord, KnowledgeRecord, KnowledgeScope};
use crate::store::UserRecord;

/// Vendor `PAGE_ITEM_COUNT = 30` (`routers/knowledge.py:65`).
pub(crate) const PAGE_SIZE: i64 = 30;
/// `ENABLE_KNOWLEDGE_FILE_RETENTION` defaults False (`config.py:1013`).
pub(crate) const RETENTION: bool = false;

pub(crate) async fn verified_user(
    state: &AppState,
    auth: &AuthUser,
) -> Result<UserRecord, ServerError> {
    let user = state
        .stores
        .users
        .get_user(auth.user_id)
        .await?
        .ok_or_else(|| {
            ServerError::Unauthorized("You do not have permission to access this resource.".into())
        })?;
    if !matches!(user.role.as_str(), "user" | "admin") {
        return Err(ServerError::Unauthorized(
            "You do not have permission to access this resource.".into(),
        ));
    }
    Ok(user)
}

#[must_use]
pub(crate) fn is_admin(user: &UserRecord) -> bool {
    user.role == "admin"
}

pub(crate) async fn scope_for(
    state: &AppState,
    user: &UserRecord,
) -> Result<KnowledgeScope, ServerError> {
    let mut group_ids = Vec::new();
    if !is_admin(user) {
        for summary in state.stores.groups.list_groups(Some(user.id)).await? {
            group_ids.push(summary.group.id);
        }
    }
    Ok(KnowledgeScope {
        user_id: user.id,
        group_ids,
        bypass: is_admin(user),
    })
}

async fn group_permission(
    state: &AppState,
    user: &UserRecord,
    section: &str,
    key: &str,
) -> Result<bool, ServerError> {
    for summary in state.stores.groups.list_groups(Some(user.id)).await? {
        let allowed = summary
            .group
            .permissions
            .as_ref()
            .and_then(|p| p.get(section))
            .and_then(|s| s.get(key))
            .and_then(Value::as_bool);
        if allowed == Some(true) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `has_permission('workspace.knowledge')` (`routers/knowledge.py:357-363`,
/// `utils/access_control/__init__.py:59-88`); default False (`config.py:1804-1808`).
pub(crate) async fn has_workspace_knowledge(
    state: &AppState,
    user: &UserRecord,
) -> Result<bool, ServerError> {
    if is_admin(user) {
        return Ok(true);
    }
    if group_permission(state, user, "workspace", "knowledge").await? {
        return Ok(true);
    }
    let configured = state.stores.configs.get("user.permissions").await?;
    Ok(configured
        .and_then(|c| {
            c.value
                .get("workspace")
                .and_then(|w| w.get("knowledge"))
                .and_then(Value::as_bool)
        })
        .unwrap_or(false))
}

pub(crate) async fn grants_for(
    state: &AppState,
    knowledge_id: Uuid,
) -> Result<Vec<AccessGrantRecord>, ServerError> {
    state
        .stores
        .access_grants
        .list_grants("knowledge", knowledge_id)
        .await
}

pub(crate) fn parse_grant_inputs(values: &[Value]) -> Vec<AccessGrantInput> {
    values
        .iter()
        .filter_map(|v| {
            let o = v.as_object()?;
            Some(AccessGrantInput {
                principal_type: o.get("principal_type")?.as_str()?.to_string(),
                principal_id: o.get("principal_id")?.as_str()?.to_string(),
                permission: o.get("permission")?.as_str()?.to_string(),
            })
        })
        .collect()
}

pub(crate) fn retrieval(state: &AppState) -> RetrievalService {
    RetrievalService::new(state.stores.knowledge_chunks.clone(), default_embedder())
}

pub(crate) fn validate_meta(meta: Option<&KnowledgeMeta>) -> Result<(), ServerError> {
    if let Some(m) = meta {
        if m.max_file_count.is_some_and(|v| v <= 0) || m.max_file_size.is_some_and(|v| v <= 0) {
            return Err(ServerError::InvalidRequest(
                "meta limits must be positive".into(),
            ));
        }
    }
    Ok(())
}

pub(crate) fn meta_value(meta: &KnowledgeMeta) -> Result<Value, ServerError> {
    serde_json::to_value(meta).map_err(|e| ServerError::Internal(e.to_string()))
}

pub(crate) fn merge_meta(existing: Option<&Value>, patch: &KnowledgeMeta) -> Value {
    let mut obj = match existing {
        Some(Value::Object(map)) => map.clone(),
        _ => Map::new(),
    };
    if let Some(v) = patch.max_file_count {
        obj.insert("max_file_count".into(), json!(v));
    }
    if let Some(v) = patch.max_file_size {
        obj.insert("max_file_size".into(), json!(v));
    }
    Value::Object(obj)
}

pub(crate) fn directory_path(dirs: &HashMap<Uuid, KnowledgeDirectoryRecord>, id: Uuid) -> String {
    let mut names = Vec::new();
    let mut current = Some(id);
    let mut seen = Vec::new();
    while let Some(did) = current {
        if seen.contains(&did) {
            break;
        }
        seen.push(did);
        let Some(dir) = dirs.get(&did) else {
            break;
        };
        names.push(dir.name.clone());
        current = dir.parent_id;
    }
    names.reverse();
    names.join("/")
}

pub(crate) fn build_breadcrumbs(
    dirs: &HashMap<Uuid, KnowledgeDirectoryRecord>,
    mut current: Option<Uuid>,
) -> Vec<KnowledgeDirectoryRecord> {
    let mut chain = Vec::new();
    let mut seen = Vec::new();
    while let Some(id) = current {
        if seen.contains(&id) {
            break;
        }
        seen.push(id);
        let Some(dir) = dirs.get(&id) else {
            break;
        };
        chain.push(dir.clone());
        current = dir.parent_id;
    }
    chain.reverse();
    chain
}

/// `_verify_directory_in_knowledge` (`routers/knowledge.py:158-173`): unset → root,
/// otherwise must exist in the KB or 404.
pub(crate) async fn verify_directory(
    state: &AppState,
    knowledge_id: Uuid,
    raw: Option<&str>,
) -> Result<Option<Uuid>, ServerError> {
    let Some(raw) = raw.filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let Some(did) = Uuid::parse_str(raw).ok() else {
        return Err(ServerError::NotFound("Target directory not found.".into()));
    };
    let dir = state
        .stores
        .knowledge
        .get_directory(did)
        .await?
        .filter(|d| d.knowledge_id == knowledge_id)
        .ok_or_else(|| ServerError::NotFound("Target directory not found.".into()))?;
    Ok(Some(dir.id))
}

/// Same as [`verify_directory`] with the vendor parent-directory detail string
/// (`routers/knowledge.py:2443`, `:2480`).
pub(crate) async fn verify_parent(
    state: &AppState,
    knowledge_id: Uuid,
    raw: Option<&str>,
) -> Result<Option<Uuid>, ServerError> {
    match verify_directory(state, knowledge_id, raw).await {
        Ok(value) => Ok(value),
        Err(ServerError::NotFound(_)) => {
            Err(ServerError::NotFound("Parent directory not found.".into()))
        }
        Err(other) => Err(other),
    }
}

pub(crate) async fn config_i64(state: &AppState, key: &str) -> Result<Option<i64>, ServerError> {
    Ok(state
        .stores
        .configs
        .get(key)
        .await?
        .and_then(|c| c.value.as_i64()))
}

fn min_opt(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    }
}

/// Vendor `get_file_limits` (`models/knowledge.py:724-732`).
pub(crate) async fn file_limits(
    state: &AppState,
    knowledge: &KnowledgeRecord,
) -> Result<(Option<i64>, Option<i64>), ServerError> {
    let global_count = config_i64(state, "knowledge.max_file_count").await?;
    let global_size = config_i64(state, "knowledge.max_file_size").await?;
    let local_count = knowledge
        .meta
        .as_ref()
        .and_then(|m| m.get("max_file_count"))
        .and_then(Value::as_i64);
    let local_size = knowledge
        .meta
        .as_ref()
        .and_then(|m| m.get("max_file_size"))
        .and_then(Value::as_i64);
    Ok((
        min_opt(global_count, local_count),
        min_opt(global_size, local_size),
    ))
}

/// Vendor `check_knowledge_upload_limits` (`routers/knowledge.py:1500-1530`).
pub(crate) async fn check_upload_limits(
    state: &AppState,
    knowledge: &KnowledgeRecord,
    count: i64,
    file_size: Option<i64>,
    exclude_file_ids: &[Uuid],
    batch: bool,
) -> Result<(), ServerError> {
    if batch {
        if let Some(limit) = config_i64(state, "knowledge.max_upload_count").await? {
            if count > limit {
                return Err(ServerError::InvalidRequest(format!(
                    "You can only upload a maximum of {limit} file(s) per batch."
                )));
            }
        }
    }
    let (max_count, max_size) = file_limits(state, knowledge).await?;
    if let Some(size) = file_size {
        for limit_mib in [config_i64(state, "rag.file.max_size").await?, max_size]
            .into_iter()
            .flatten()
        {
            if size > limit_mib.saturating_mul(1024 * 1024) {
                return Err(ServerError::InvalidRequest(format!(
                    "File is too large ({limit_mib} MB)."
                )));
            }
        }
    }
    if let Some(limit) = max_count {
        if count > 0 {
            let links = state.stores.knowledge.list_file_links(knowledge.id).await?;
            let current = i64::try_from(
                links
                    .iter()
                    .filter(|l| !exclude_file_ids.contains(&l.file_id))
                    .count(),
            )
            .unwrap_or(i64::MAX);
            if current + count > limit {
                return Err(ServerError::InvalidRequest(format!(
                    "Knowledge base file limit exceeded ({limit} files maximum)."
                )));
            }
        }
    }
    Ok(())
}

/// Strip a deleted KB from workspace models' `meta.knowledge` lists
/// (`routers/knowledge.py:1875-1908`).
pub(crate) async fn strip_knowledge_from_models(
    state: &AppState,
    knowledge_id: Uuid,
) -> Result<(), ServerError> {
    let id_text = knowledge_id.to_string();
    for model in state.stores.models.list_models().await? {
        let Some(Value::Array(list)) = model
            .meta
            .as_ref()
            .and_then(|m| m.get("knowledge"))
            .cloned()
        else {
            continue;
        };
        let filtered: Vec<Value> = list
            .iter()
            .filter(|k| k.get("id").and_then(Value::as_str) != Some(id_text.as_str()))
            .cloned()
            .collect();
        if filtered.len() == list.len() {
            continue;
        }
        let mut meta = model.meta.clone().unwrap_or(Value::Object(Map::new()));
        if let Some(obj) = meta.as_object_mut() {
            obj.insert("knowledge".into(), Value::Array(filtered));
        }
        let mut updated = model.clone();
        updated.meta = Some(meta);
        updated.updated_at = Utc::now();
        let model_id = updated.id.clone();
        state.stores.models.update_model(&model_id, updated).await?;
    }
    Ok(())
}
