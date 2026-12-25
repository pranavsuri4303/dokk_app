//! R6 `NotImplemented` stubs for the content/extraction routes. Extracted text
//! and binary blobs are owned by Wave D knowledge + a storage provider.

use axum::extract::{Path, State};
use axum::response::Json;
use serde_json::Value;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;

fn not_implemented(what: &str) -> ServerError {
    ServerError::Internal(format!("NotImplemented: {what}"))
}

pub async fn data_content(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<Uuid>,
) -> Result<Json<Value>, ServerError> {
    Err(not_implemented(
        "GET /api/v1/files/{id}/data/content requires the Wave D extraction store",
    ))
}

pub async fn update_data_content(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<Uuid>,
) -> Result<Json<Value>, ServerError> {
    Err(not_implemented(
        "POST /api/v1/files/{id}/data/content/update requires the Wave D indexer",
    ))
}

pub async fn content(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<Uuid>,
) -> Result<Json<Value>, ServerError> {
    Err(not_implemented(
        "GET /api/v1/files/{id}/content requires a blob storage provider",
    ))
}

pub async fn content_html(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<Uuid>,
) -> Result<Json<Value>, ServerError> {
    Err(not_implemented(
        "GET /api/v1/files/{id}/content/html requires a blob storage provider",
    ))
}

pub async fn content_named(
    _state: State<AppState>,
    _auth: AuthUser,
    _path: Path<(Uuid, String)>,
) -> Result<Json<Value>, ServerError> {
    Err(not_implemented(
        "GET /api/v1/files/{id}/content/{file_name} requires a blob storage provider",
    ))
}
