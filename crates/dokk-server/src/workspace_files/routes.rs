//! Workspace-files HTTP handlers (mounted by the integrator in `app_routes.rs`).
#![allow(missing_docs, clippy::missing_errors_doc)]

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::header::{CONTENT_LENGTH, CONTENT_TYPE};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;

use super::service::WorkspaceFileService;
use super::types::{
    ListFilesQuery, RawQuery, StatQuery, TextQuery, WorkspaceFileStat, WorkspaceFileText,
    WorkspaceFilesListing, WorkspaceFilesSearchRequest, WorkspaceFilesSearchResult,
};

fn service(state: &AppState) -> WorkspaceFileService {
    WorkspaceFileService::new(state.stores.workspaces.clone())
}

/// Workspace-files routes for the integrator to merge.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/workspaces/{id}/files", get(list_files))
        .route("/api/v1/workspaces/{id}/files/search", post(search_files))
        .route("/api/v1/workspaces/{id}/file/stat", get(stat_file))
        .route("/api/v1/workspaces/{id}/file/text", get(text_file))
        .route("/api/v1/workspaces/{id}/file/raw", get(raw_file))
}

pub async fn list_files(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(query): Query<ListFilesQuery>,
) -> Result<Json<WorkspaceFilesListing>, ServerError> {
    let listing = service(&state)
        .list(
            id,
            auth.user_id,
            query.path,
            query.hidden.unwrap_or(false),
            query.respect_ignore.unwrap_or(false),
        )
        .await?;
    Ok(Json(listing))
}

pub async fn stat_file(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(query): Query<StatQuery>,
) -> Result<Json<WorkspaceFileStat>, ServerError> {
    Ok(Json(
        service(&state).stat(id, auth.user_id, query.path).await?,
    ))
}

pub async fn text_file(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(query): Query<TextQuery>,
) -> Result<Json<WorkspaceFileText>, ServerError> {
    Ok(Json(
        service(&state)
            .text(id, auth.user_id, query.path, query.offset, query.limit)
            .await?,
    ))
}

pub async fn raw_file(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(query): Query<RawQuery>,
) -> Result<Response, ServerError> {
    let bytes = service(&state)
        .raw(id, auth.user_id, query.path, query.offset, query.length)
        .await?;
    let length = bytes.len();
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, "application/octet-stream")
        .header(CONTENT_LENGTH, length.to_string())
        .body(Body::from(bytes))
        .map_err(|_| ServerError::Internal("failed to build raw response".into()))
}

pub async fn search_files(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<WorkspaceFilesSearchRequest>,
) -> Result<Json<WorkspaceFilesSearchResult>, ServerError> {
    Ok(Json(service(&state).search(id, auth.user_id, body).await?))
}
