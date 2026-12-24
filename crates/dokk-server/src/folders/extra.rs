use axum::extract::{Path, State};
use axum::response::Json;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;

pub async fn update_folder_access(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<Uuid>,
) -> Result<Json<bool>, ServerError> {
    Err(ServerError::Internal(
        "NotImplemented: folder access grants (POST /api/v1/folders/{id}/access/update) requires access_grants store".into(),
    ))
}

pub async fn list_folder_chats(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<Uuid>,
) -> Result<Json<serde_json::Value>, ServerError> {
    Err(ServerError::Internal(
        "NotImplemented: folder board chats (GET /api/v1/folders/{id}/shared/chats) requires chat status/meta join".into(),
    ))
}

pub async fn mark_folder_read(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<Uuid>,
) -> Result<Json<serde_json::Value>, ServerError> {
    Err(ServerError::Internal(
        "NotImplemented: mark folder read (POST /api/v1/folders/{id}/read) requires unread-count infrastructure".into(),
    ))
}

pub async fn get_folder_view(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<Uuid>,
) -> Result<Json<serde_json::Value>, ServerError> {
    Err(ServerError::Internal(
        "NotImplemented: folder view state (GET /api/v1/folders/{id}/view) requires folder_views store".into(),
    ))
}

pub async fn update_folder_view(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<Uuid>,
) -> Result<Json<serde_json::Value>, ServerError> {
    Err(ServerError::Internal(
        "NotImplemented: folder view update (POST /api/v1/folders/{id}/view) requires optimistic revision CAS".into(),
    ))
}

pub async fn list_folder_automations(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<Uuid>,
) -> Result<Json<serde_json::Value>, ServerError> {
    Err(ServerError::Internal(
        "NotImplemented: folder automations (GET /api/v1/folders/{id}/automations) requires automations domain".into(),
    ))
}

pub async fn list_folder_notes(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<Uuid>,
) -> Result<Json<serde_json::Value>, ServerError> {
    Err(ServerError::Internal(
        "NotImplemented: folder notes (GET /api/v1/folders/{id}/notes) requires notes domain"
            .into(),
    ))
}

pub async fn list_folder_library(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<Uuid>,
) -> Result<Json<serde_json::Value>, ServerError> {
    Err(ServerError::Internal(
        "NotImplemented: folder library (GET /api/v1/folders/{id}/library) requires notes/canvases/artifacts domain".into(),
    ))
}

pub async fn list_folder_participants(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<Uuid>,
) -> Result<Json<serde_json::Value>, ServerError> {
    Err(ServerError::Internal(
        "NotImplemented: folder participants (GET /api/v1/folders/{id}/users) requires chat participant aggregation".into(),
    ))
}

pub async fn list_folder_tag_counts(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<Uuid>,
) -> Result<Json<serde_json::Value>, ServerError> {
    Err(ServerError::Internal(
        "NotImplemented: folder tag counts (GET /api/v1/folders/{id}/tags) requires tag-domain aggregation".into(),
    ))
}

pub async fn set_folder_chat_status(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<(Uuid, Uuid)>,
) -> Result<Json<serde_json::Value>, ServerError> {
    Err(ServerError::Internal(
        "NotImplemented: folder chat status (PATCH /api/v1/folders/{id}/chats/{chat_id}/status) requires board-status infra".into(),
    ))
}

pub async fn set_folder_chat_priority(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<(Uuid, Uuid)>,
) -> Result<Json<serde_json::Value>, ServerError> {
    Err(ServerError::Internal(
        "NotImplemented: folder chat priority (PATCH /api/v1/folders/{id}/chats/{chat_id}/priority) requires board-priority infra".into(),
    ))
}
