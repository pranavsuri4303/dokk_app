//! Workspaces HTTP handlers (mounted by the integrator in `app_routes.rs`).
#![allow(missing_docs, clippy::missing_errors_doc)]

use axum::extract::{Path, State};
use axum::routing::{get, put};
use axum::{Json, Router};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;

use super::service::WorkspaceService;
use super::types::{
    CreateWorkspaceRequest, CreateWorkspaceResponse, EnvironmentView, RenameWorkspaceRequest,
    ReplaceWorkspaceResourcesRequest, SessionEnvironmentView, WorkspaceView,
};

fn service(state: &AppState) -> WorkspaceService {
    WorkspaceService::new(state.stores.workspaces.clone(), state.stores.chats.clone())
}

/// Workspace routes for the integrator to merge.
pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/workspaces",
            get(list_workspaces).post(create_workspace),
        )
        .route(
            "/api/v1/workspaces/{id}",
            get(get_workspace)
                .patch(rename_workspace)
                .delete(delete_workspace),
        )
        .route(
            "/api/v1/workspaces/{id}/resources",
            put(replace_workspace_resources),
        )
        .route(
            "/api/v1/workspaces/{id}/sessions",
            get(list_workspace_sessions),
        )
        .route(
            "/api/v1/workspaces/{id}/sessions/{session_id}",
            put(attach_workspace_session).delete(detach_workspace_session),
        )
}

pub async fn list_workspaces(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<WorkspaceView>>, ServerError> {
    Ok(Json(service(&state).list(auth.user_id).await?))
}

pub async fn create_workspace(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CreateWorkspaceRequest>,
) -> Result<Json<CreateWorkspaceResponse>, ServerError> {
    let response = service(&state).create(auth.user_id, &body.path).await?;
    Ok(Json(response))
}

pub async fn get_workspace(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<WorkspaceView>, ServerError> {
    Ok(Json(service(&state).get(id, auth.user_id).await?))
}

pub async fn rename_workspace(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<RenameWorkspaceRequest>,
) -> Result<Json<WorkspaceView>, ServerError> {
    Ok(Json(
        service(&state)
            .rename(id, auth.user_id, &body.title)
            .await?,
    ))
}

pub async fn delete_workspace(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<bool>, ServerError> {
    Ok(Json(service(&state).delete(id, auth.user_id).await?))
}

pub async fn replace_workspace_resources(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<ReplaceWorkspaceResourcesRequest>,
) -> Result<Json<EnvironmentView>, ServerError> {
    Ok(Json(
        service(&state)
            .set_resources(id, auth.user_id, &body.resources)
            .await?,
    ))
}

pub async fn list_workspace_sessions(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<SessionEnvironmentView>>, ServerError> {
    Ok(Json(service(&state).list_sessions(id, auth.user_id).await?))
}

pub async fn attach_workspace_session(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, session_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<SessionEnvironmentView>, ServerError> {
    Ok(Json(
        service(&state)
            .attach_session(id, auth.user_id, session_id)
            .await?,
    ))
}

pub async fn detach_workspace_session(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, session_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<bool>, ServerError> {
    Ok(Json(
        service(&state)
            .detach_session(id, auth.user_id, session_id)
            .await?,
    ))
}
