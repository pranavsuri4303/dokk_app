use axum::extract::{Path, Query, State};
use axum::response::Json;
use chrono::Utc;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::folders::types::{
    CreateFolderRequest, DeleteFolderQuery, FolderResponse, UpdateFolderExpandedRequest,
    UpdateFolderParentRequest, UpdateFolderRequest,
};
use crate::store::FolderRecord;

pub async fn list_folders(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<FolderResponse>>, ServerError> {
    let folders = state.stores.folders.list_folders(auth.user_id).await?;
    Ok(Json(folders.into_iter().map(Into::into).collect()))
}

pub async fn create_folder(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CreateFolderRequest>,
) -> Result<Json<FolderResponse>, ServerError> {
    if body.name.trim().is_empty() {
        return Err(ServerError::InvalidRequest("folder name required".into()));
    }
    let unique = state
        .stores
        .folders
        .check_name_unique(auth.user_id, body.parent_id, &body.name, None)
        .await?;
    if !unique {
        return Err(ServerError::Conflict("folder already exists".into()));
    }
    let now = Utc::now();
    let record = FolderRecord {
        id: Uuid::now_v7(),
        user_id: auth.user_id,
        parent_id: body.parent_id,
        name: body.name,
        is_expanded: true,
        created_at: now,
        updated_at: now,
    };
    let created = state.stores.folders.create_folder(record).await?;
    Ok(Json(created.into()))
}

pub async fn get_folder(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<FolderResponse>, ServerError> {
    let folder = state
        .stores
        .folders
        .get_folder(id)
        .await?
        .ok_or_else(|| ServerError::NotFound("folder not found".into()))?;
    if folder.user_id != auth.user_id {
        return Err(ServerError::NotFound("folder not found".into()));
    }
    Ok(Json(folder.into()))
}

pub async fn update_folder(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateFolderRequest>,
) -> Result<Json<FolderResponse>, ServerError> {
    let updated = state
        .stores
        .folders
        .update_folder(id, auth.user_id, body.name)
        .await?;
    Ok(Json(updated.into()))
}

pub async fn update_folder_parent(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateFolderParentRequest>,
) -> Result<Json<FolderResponse>, ServerError> {
    let updated = state
        .stores
        .folders
        .update_folder_parent(id, auth.user_id, body.parent_id)
        .await?;
    Ok(Json(updated.into()))
}

pub async fn update_folder_expanded(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateFolderExpandedRequest>,
) -> Result<Json<FolderResponse>, ServerError> {
    let updated = state
        .stores
        .folders
        .update_folder_expanded(id, auth.user_id, body.is_expanded)
        .await?;
    Ok(Json(updated.into()))
}

pub async fn delete_folder(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(query): Query<DeleteFolderQuery>,
) -> Result<Json<bool>, ServerError> {
    if query.delete_contents.unwrap_or(true) {
        let _ = state.stores.folders.delete_folder(id, auth.user_id).await?;
    } else {
        let _ = state
            .stores
            .folders
            .update_folder_parent(id, auth.user_id, None)
            .await?;
        let _ = state.stores.folders.delete_folder(id, auth.user_id).await?;
    }
    Ok(Json(true))
}

pub async fn list_active_folders(
    _state: State<AppState>,
    _auth: AuthUser,
) -> Result<Json<Vec<serde_json::Value>>, ServerError> {
    Err(ServerError::Internal(
        "NotImplemented: active folders (GET /api/v1/folders/active) requires live-chat run state and browser-tab discovery".into(),
    ))
}
