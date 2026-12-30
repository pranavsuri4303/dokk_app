//! Workspace-changes HTTP handlers (mounted by the integrator in `app_routes.rs`).
#![allow(missing_docs, clippy::missing_errors_doc)]

use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;

use super::service::WorkspaceChangeService;
use super::types::{ChangesQuery, DiffQuery, WorkspaceChangeDiff, WorkspaceChanges};

fn service(state: &AppState) -> WorkspaceChangeService {
    WorkspaceChangeService::new(state.stores.workspaces.clone())
}

/// Workspace-changes routes for the integrator to merge.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/workspaces/{id}/changes", get(list_changes))
        .route("/api/v1/workspaces/{id}/changes/diff", get(diff_change))
}

pub async fn list_changes(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(query): Query<ChangesQuery>,
) -> Result<Json<WorkspaceChanges>, ServerError> {
    Ok(Json(
        service(&state)
            .changes(
                id,
                auth.user_id,
                query.base,
                query.include_untracked.unwrap_or(true),
            )
            .await?,
    ))
}

pub async fn diff_change(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(query): Query<DiffQuery>,
) -> Result<Json<WorkspaceChangeDiff>, ServerError> {
    Ok(Json(
        service(&state)
            .diff(
                id,
                auth.user_id,
                query.path,
                query.staged.unwrap_or(false),
                query.base,
            )
            .await?,
    ))
}
