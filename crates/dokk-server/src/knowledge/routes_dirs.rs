#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use axum::extract::{Path, Query, State};
use axum::response::Json;
use axum::routing::{delete, post};
use axum::Router;
use chrono::Utc;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::knowledge::access::{
    grants_for, is_admin, retrieval, verified_user, verify_directory, verify_parent, RETENTION,
};
use crate::knowledge::routes_batch::load_write_strict;
use crate::knowledge::routes_files::load_writable_kb;
use crate::knowledge::types::{
    DirectoryCreateForm, DirectoryUpdateForm, FileMoveForm, KnowledgeBaseDto,
    KnowledgeDirectoryModel, KnowledgeResponse, ResetQuery,
};
use crate::store::knowledge::{KnowledgeDirectoryRecord, KnowledgeFileLink, KnowledgeRecord};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/knowledge/{id}/dirs/create", post(create_directory))
        .route(
            "/api/v1/knowledge/{id}/dirs/{dir_id}/update",
            post(update_directory),
        )
        .route(
            "/api/v1/knowledge/{id}/dirs/{dir_id}/delete",
            delete(delete_directory),
        )
        .route("/api/v1/knowledge/{id}/file/move", post(move_file))
        .route("/api/v1/knowledge/{id}/reset", post(reset_knowledge))
}

/// `POST /api/v1/knowledge/{id}/dirs/create`.
pub async fn create_directory(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(form): Json<DirectoryCreateForm>,
) -> Result<Json<KnowledgeDirectoryModel>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let (kid, _) = load_write_strict(&state, &user, &id).await?;
    let parent_id = verify_parent(&state, kid, form.parent_id.as_deref()).await?;
    let now = Utc::now();
    let record = KnowledgeDirectoryRecord {
        id: Uuid::now_v7(),
        knowledge_id: kid,
        parent_id,
        name: form.name,
        user_id: user.id,
        created_at: now,
        updated_at: now,
    };
    let created = state
        .stores
        .knowledge
        .create_directory(record)
        .await?
        .ok_or_else(|| {
            ServerError::InvalidRequest(
                "Failed to create directory. A directory with this name may already exist at this level."
                    .into(),
            )
        })?;
    Ok(Json(created.into()))
}

/// `POST /api/v1/knowledge/{id}/dirs/{dir_id}/update`.
pub async fn update_directory(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, dir_id)): Path<(String, String)>,
    Json(form): Json<DirectoryUpdateForm>,
) -> Result<Json<KnowledgeDirectoryModel>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let (kid, _) = load_write_strict(&state, &user, &id).await?;
    let Some(did) = Uuid::parse_str(&dir_id).ok() else {
        return Err(ServerError::NotFound("Not found".into()));
    };
    let dir = state
        .stores
        .knowledge
        .get_directory(did)
        .await?
        .filter(|d| d.knowledge_id == kid)
        .ok_or_else(|| ServerError::NotFound("Not found".into()))?;
    let parent_change: Option<Option<Uuid>> = match form.parent_id {
        None => None,
        Some(None) => Some(None),
        Some(Some(ref raw)) if raw == "__unset__" => None,
        Some(Some(raw)) => Some(verify_parent(&state, kid, Some(raw.as_str())).await?),
    };
    let updated = state
        .stores
        .knowledge
        .update_directory(
            dir.id,
            form.name.as_deref(),
            parent_change,
        )
        .await?
        .ok_or_else(|| {
            ServerError::InvalidRequest(
                "Failed to update directory. This may be caused by a naming conflict or circular move."
                    .into(),
            )
        })?;
    Ok(Json(updated.into()))
}

/// `DELETE /api/v1/knowledge/{id}/dirs/{dir_id}/delete`.
pub async fn delete_directory(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, dir_id)): Path<(String, String)>,
    Query(query): Query<MoveFilesQuery>,
) -> Result<Json<Value>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let (kid, _) = load_write_strict(&state, &user, &id).await?;
    let Some(did) = Uuid::parse_str(&dir_id).ok() else {
        return Err(ServerError::NotFound("Not found".into()));
    };
    let dir = state
        .stores
        .knowledge
        .get_directory(did)
        .await?
        .filter(|d| d.knowledge_id == kid)
        .ok_or_else(|| ServerError::NotFound("Not found".into()))?;
    let move_files = query.move_files.unwrap_or(true);
    let outcome = state
        .stores
        .knowledge
        .delete_directory(kid, dir.id, move_files)
        .await?;
    if !outcome.deleted {
        return Err(ServerError::Internal("Failed to delete directory.".into()));
    }
    for file_id in &outcome.file_ids {
        let _ = retrieval(&state).remove_file(kid, *file_id).await;
        if !RETENTION {
            let owned = state
                .stores
                .files
                .get_file(*file_id)
                .await?
                .is_some_and(|f| f.user_id == user.id || is_admin(&user));
            if owned {
                let _ = state.stores.files.delete_file(*file_id).await;
            }
        }
    }
    Ok(Json(json!({
        "status": true,
        "file_ids": outcome.file_ids,
    })))
}

#[derive(Debug, serde::Deserialize)]
pub struct MoveFilesQuery {
    pub move_files: Option<bool>,
}

/// `POST /api/v1/knowledge/{id}/file/move`.
pub async fn move_file(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(form): Json<FileMoveForm>,
) -> Result<Json<Value>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let (kid, _) = load_write_strict(&state, &user, &id).await?;
    let Some(file_id) = Uuid::parse_str(&form.file_id).ok() else {
        return Err(ServerError::NotFound("Not found".into()));
    };
    if state
        .stores
        .knowledge
        .get_file_link(kid, file_id)
        .await?
        .is_none()
    {
        return Err(ServerError::NotFound("Not found".into()));
    }
    let directory_id = verify_directory(&state, kid, form.directory_id.as_deref()).await?;
    if !state
        .stores
        .knowledge
        .set_file_directory(kid, file_id, directory_id)
        .await?
    {
        return Err(ServerError::Internal("Failed to move file.".into()));
    }
    Ok(Json(json!({"status": true})))
}

/// `POST /api/v1/knowledge/{id}/reset` — unlink all files, clear chunks/dirs.
pub async fn reset_knowledge(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Query(query): Query<ResetQuery>,
) -> Result<Json<KnowledgeResponse>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let (kid, knowledge, grants): (Uuid, KnowledgeRecord, Vec<crate::store::AccessGrantRecord>) =
        load_writable_kb(&state, &user, &id).await?;
    let include_directories = query.include_directories.unwrap_or(true);
    let links: Vec<KnowledgeFileLink> = state.stores.knowledge.list_file_links(kid).await?;
    let _ = retrieval(&state).clear_knowledge(kid).await;
    let _ = state.stores.knowledge.remove_all_file_links(kid).await?;
    if include_directories {
        let _ = state.stores.knowledge.delete_all_directories(kid).await?;
    }
    state.stores.knowledge.touch_knowledge(kid).await?;
    if !RETENTION {
        for link in links {
            let owner_ok = is_admin(&user)
                || state
                    .stores
                    .files
                    .get_file(link.file_id)
                    .await?
                    .is_some_and(|f| f.user_id == user.id);
            if owner_ok {
                let _ = state.stores.files.delete_file(link.file_id).await;
            }
        }
    }
    let refreshed = state
        .stores
        .knowledge
        .get_knowledge(kid)
        .await?
        .unwrap_or(knowledge);
    let fresh_grants = grants_for(&state, kid).await.unwrap_or(grants);
    Ok(Json(KnowledgeResponse {
        knowledge: KnowledgeBaseDto::new(&refreshed, fresh_grants),
        files: None,
    }))
}
