#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::response::Json;
use axum::routing::{get, post};
use axum::Router;
use chrono::Utc;
use serde_json::Value;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::files::types::FileResponse;
use crate::knowledge::access::{
    build_breadcrumbs, check_upload_limits, directory_path, grants_for, is_admin, retrieval,
    scope_for, verified_user, verify_directory, PAGE_SIZE, RETENTION,
};
use crate::knowledge::retrieval::file_text;
use crate::knowledge::types::{
    FileMetadataResponse, FileUserResponse, GetFilesQuery, KnowledgeDirectoryModel,
    KnowledgeFileIdForm, KnowledgeFileListResponse, KnowledgeFilesResponse, RemoveFileQuery,
    UserBrief,
};
use crate::store::knowledge::{
    has_read_access, has_write_access, KnowledgeDirectoryRecord, KnowledgeFileLink, KnowledgeRecord,
};
use crate::store::{ContentStatus, FileRecord, UserRecord};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/knowledge/{id}/files", get(get_knowledge_files))
        .route("/api/v1/knowledge/{id}/file/add", post(add_file))
        .route("/api/v1/knowledge/{id}/file/update", post(update_file))
        .route("/api/v1/knowledge/{id}/file/remove", post(remove_file))
}

fn kb_not_found() -> ServerError {
    ServerError::InvalidRequest("Knowledge base not found.".into())
}

fn forbidden() -> ServerError {
    ServerError::InvalidRequest("You do not have permission to access this resource.".into())
}

/// Loads a KB the caller can write, mapping unknown id and no-write to 400
/// (vendor `routers/knowledge.py:1564-1595`).
pub(crate) async fn load_writable_kb(
    state: &AppState,
    user: &UserRecord,
    id: &str,
) -> Result<(Uuid, KnowledgeRecord, Vec<crate::store::AccessGrantRecord>), ServerError> {
    let Some(kid) = Uuid::parse_str(id).ok() else {
        return Err(kb_not_found());
    };
    let knowledge = state
        .stores
        .knowledge
        .get_knowledge(kid)
        .await?
        .ok_or_else(kb_not_found)?;
    let scope = scope_for(state, user).await?;
    let grants = grants_for(state, kid).await?;
    if !has_write_access(&knowledge, &grants, &scope) {
        return Err(forbidden());
    }
    Ok((kid, knowledge, grants))
}

/// `GET /api/v1/knowledge/{id}/files` — 400 on unknown id/no read access.
#[allow(clippy::too_many_lines)]
pub async fn get_knowledge_files(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Query(query): Query<GetFilesQuery>,
) -> Result<Json<KnowledgeFileListResponse>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let Some(kid) = Uuid::parse_str(&id).ok() else {
        return Err(kb_not_found());
    };
    let knowledge = state
        .stores
        .knowledge
        .get_knowledge(kid)
        .await?
        .ok_or_else(kb_not_found)?;
    let scope = scope_for(&state, &user).await?;
    let grants = grants_for(&state, kid).await?;
    if !has_read_access(&knowledge, &grants, &scope) {
        return Err(forbidden());
    }
    let page = query.page.unwrap_or(1).max(1);
    let limit = if is_admin(&user) {
        query.limit.map_or(PAGE_SIZE, |l| l.max(1))
    } else {
        PAGE_SIZE
    };
    let skip = (page - 1).saturating_mul(limit);
    let dir_scope: Option<Option<Uuid>> = match query.directory_id.as_deref() {
        None => None,
        Some("") => Some(None),
        Some(raw) => {
            let did = verify_directory(&state, kid, Some(raw))
                .await?
                .ok_or_else(|| ServerError::NotFound("Target directory not found.".into()))?;
            Some(Some(did))
        }
    };
    let needle = query.query.unwrap_or_default().trim().to_lowercase();
    let include_content = query.include_content.unwrap_or(false);
    let links = state.stores.knowledge.list_file_links(kid).await?;
    let mut rows: Vec<(KnowledgeFileLink, FileRecord)> = Vec::new();
    for link in links {
        if let Some(scope_dir) = &dir_scope {
            if link.directory_id != *scope_dir {
                continue;
            }
        }
        match query.view_option.as_deref() {
            Some("created") if link.user_id != user.id => continue,
            Some("shared") if link.user_id == user.id => continue,
            _ => {}
        }
        let Some(file) = state.stores.files.get_file(link.file_id).await? else {
            continue;
        };
        if !needle.is_empty() {
            let name_hit = file.filename.to_lowercase().contains(&needle);
            let content_hit = include_content
                && file_text(&file).is_some_and(|t| t.to_lowercase().contains(&needle));
            if !name_hit && !content_hit {
                continue;
            }
        }
        rows.push((link, file));
    }
    let asc = query.direction.as_deref() == Some("asc");
    let order = query.order_by.as_deref();
    rows.sort_by(|a, b| {
        let ord = match order {
            Some("name") => a.1.filename.cmp(&b.1.filename),
            Some("created_at") => a.1.created_at.cmp(&b.1.created_at),
            _ => a.1.updated_at.cmp(&b.1.updated_at),
        };
        let ord = if asc { ord } else { ord.reverse() };
        ord.then(a.1.id.cmp(&b.1.id))
    });
    let total = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    let skip_u = usize::try_from(skip).unwrap_or(0);
    let limit_u = usize::try_from(limit.max(1)).unwrap_or(0);
    let page_rows: Vec<_> = rows.into_iter().skip(skip_u).take(limit_u).collect();
    let dirs = state.stores.knowledge.list_directories(kid).await?;
    let dir_map: HashMap<Uuid, KnowledgeDirectoryRecord> =
        dirs.iter().map(|d| (d.id, d.clone())).collect();
    let parent_for_list = match &dir_scope {
        Some(Some(dir_id)) => Some(*dir_id),
        _ => None,
    };
    let directories: Vec<KnowledgeDirectoryModel> = dirs
        .iter()
        .filter(|d| d.parent_id == parent_for_list)
        .cloned()
        .map(Into::into)
        .collect();
    let crumb_start = match &dir_scope {
        Some(Some(dir_id)) => Some(*dir_id),
        _ => None,
    };
    let breadcrumbs: Vec<KnowledgeDirectoryModel> = build_breadcrumbs(&dir_map, crumb_start)
        .into_iter()
        .map(Into::into)
        .collect();
    let mut user_cache: HashMap<Uuid, Option<UserBrief>> = HashMap::new();
    let mut items = Vec::with_capacity(page_rows.len());
    for (link, file) in page_rows {
        let owner = if let Some(cached) = user_cache.get(&link.user_id) {
            cached.clone()
        } else {
            let loaded = state
                .stores
                .users
                .get_user(link.user_id)
                .await?
                .map(UserBrief::from);
            user_cache.insert(link.user_id, loaded.clone());
            loaded
        };
        let dir_path = link
            .directory_id
            .map(|d| directory_path(&dir_map, d))
            .unwrap_or_default();
        items.push(FileUserResponse {
            file: FileResponse::from_record(&file, false),
            directory_id: link.directory_id,
            directory_path: dir_path,
            has_original: file.path.is_some(),
            user: owner,
            collection: None,
        });
    }
    Ok(Json(KnowledgeFileListResponse {
        items,
        directories,
        breadcrumbs,
        total,
    }))
}

/// `POST /api/v1/knowledge/{id}/file/add` — link + index a processed file.
pub async fn add_file(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(form): Json<KnowledgeFileIdForm>,
) -> Result<Json<KnowledgeFilesResponse>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let (kid, knowledge, grants) = load_writable_kb(&state, &user, &id).await?;
    let directory_id = verify_directory(&state, kid, form.directory_id.as_deref()).await?;
    let file_id = Uuid::parse_str(&form.file_id)
        .map_err(|_| ServerError::InvalidRequest("File not found.".into()))?;
    let file = state
        .stores
        .files
        .get_file(file_id)
        .await?
        .ok_or_else(|| ServerError::InvalidRequest("File not found.".into()))?;
    if file.content_status != ContentStatus::Ready {
        return Err(ServerError::InvalidRequest(
            "File is not processed yet.".into(),
        ));
    }
    if file.user_id != user.id && !is_admin(&user) {
        return Err(ServerError::Forbidden(
            "You do not have permission to access this resource.".into(),
        ));
    }
    let already_linked = state
        .stores
        .knowledge
        .get_file_link(kid, file_id)
        .await?
        .is_some();
    if !already_linked {
        let size = file
            .meta
            .as_ref()
            .and_then(|m| m.get("size"))
            .and_then(Value::as_i64);
        check_upload_limits(&state, &knowledge, 1, size, &[file_id], true).await?;
        let now = Utc::now();
        let link = KnowledgeFileLink {
            id: Uuid::now_v7(),
            knowledge_id: kid,
            file_id,
            directory_id,
            user_id: user.id,
            created_at: now,
            updated_at: now,
        };
        if state.stores.knowledge.add_file_link(link).await?.is_none() {
            return Err(ServerError::InvalidRequest(format!(
                "Failed to link file {file_id} to knowledge {kid}"
            )));
        }
    }
    let service = retrieval(&state);
    if let Err(e) = service.index_file(kid, &file).await {
        if !already_linked {
            let _ = state.stores.knowledge.remove_file_link(kid, file_id).await;
            let _ = service.remove_file(kid, file_id).await;
        }
        return Err(ServerError::InvalidRequest(e.to_string()));
    }
    let files = Some(vec![FileMetadataResponse::from(&file)]);
    Ok(Json(KnowledgeFilesResponse::new(
        &knowledge, grants, files, false,
    )))
}

/// `POST /api/v1/knowledge/{id}/file/update` — re-index a linked file.
pub async fn update_file(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(form): Json<KnowledgeFileIdForm>,
) -> Result<Json<KnowledgeFilesResponse>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let (kid, knowledge, grants) = load_writable_kb(&state, &user, &id).await?;
    let file_id = Uuid::parse_str(&form.file_id)
        .map_err(|_| ServerError::InvalidRequest("File not found.".into()))?;
    let file = state
        .stores
        .files
        .get_file(file_id)
        .await?
        .ok_or_else(|| ServerError::InvalidRequest("File not found.".into()))?;
    if state
        .stores
        .knowledge
        .get_file_link(kid, file_id)
        .await?
        .is_none()
    {
        return Err(ServerError::InvalidRequest("File not found.".into()));
    }
    let service = retrieval(&state);
    let _ = service.remove_file(kid, file_id).await;
    if let Err(e) = service.index_file(kid, &file).await {
        return Err(ServerError::InvalidRequest(e.to_string()));
    }
    let files = Some(vec![FileMetadataResponse::from(&file)]);
    Ok(Json(KnowledgeFilesResponse::new(
        &knowledge, grants, files, false,
    )))
}

/// `POST /api/v1/knowledge/{id}/file/remove` — unlink; optionally delete the file.
pub async fn remove_file(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Query(query): Query<RemoveFileQuery>,
    Json(form): Json<KnowledgeFileIdForm>,
) -> Result<Json<KnowledgeFilesResponse>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let (kid, knowledge, grants) = load_writable_kb(&state, &user, &id).await?;
    let file_id = Uuid::parse_str(&form.file_id)
        .map_err(|_| ServerError::InvalidRequest("File not found.".into()))?;
    let file = state
        .stores
        .files
        .get_file(file_id)
        .await?
        .ok_or_else(|| ServerError::InvalidRequest("File not found.".into()))?;
    if state
        .stores
        .knowledge
        .get_file_link(kid, file_id)
        .await?
        .is_none()
    {
        return Err(ServerError::InvalidRequest("File not found.".into()));
    }
    let _ = state
        .stores
        .knowledge
        .remove_file_link(kid, file_id)
        .await?;
    let _ = retrieval(&state).remove_file(kid, file_id).await;
    let delete_file = query.delete_file.unwrap_or(!RETENTION);
    if delete_file && (file.user_id == user.id || is_admin(&user)) {
        let _ = state.stores.files.delete_file(file_id).await;
    }
    Ok(Json(KnowledgeFilesResponse::new(
        &knowledge,
        grants,
        Some(Vec::new()),
        false,
    )))
}
