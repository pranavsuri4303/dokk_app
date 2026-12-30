//! MCP HTTP handlers (mounted by the integrator in `app_routes.rs`).
#![allow(missing_docs, clippy::missing_errors_doc)]

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;

use super::service::McpServerService;
use super::types::{
    CreateMcpServerRequest, McpServerStatusView, McpServerView, McpToolView, UpdateMcpServerRequest,
};

fn service(state: &AppState) -> McpServerService {
    McpServerService::new(state.stores.mcp.clone(), super::runtime::global().clone())
}

/// MCP server routes for the integrator to merge.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/mcp/servers", get(list_servers).post(create_server))
        .route(
            "/api/v1/mcp/servers/{id}",
            get(get_server).delete(delete_server),
        )
        .route("/api/v1/mcp/servers/{id}/update", post(update_server))
        .route("/api/v1/mcp/servers/{id}/connect", post(connect_server))
        .route(
            "/api/v1/mcp/servers/{id}/disconnect",
            post(disconnect_server),
        )
        .route("/api/v1/mcp/servers/{id}/restart", post(restart_server))
        .route("/api/v1/mcp/servers/{id}/status", get(get_server_status))
        .route("/api/v1/mcp/servers/{id}/tools", get(list_server_tools))
}

pub async fn list_servers(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<McpServerView>>, ServerError> {
    let views = service(&state).list(auth.user_id).await?;
    Ok(Json(views))
}

pub async fn create_server(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CreateMcpServerRequest>,
) -> Result<Json<McpServerView>, ServerError> {
    let record = service(&state).create(auth.user_id, body).await?;
    Ok(Json(record))
}

pub async fn get_server(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<McpServerView>, ServerError> {
    let record = service(&state).get(id, auth.user_id).await?;
    Ok(Json(record))
}

pub async fn delete_server(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<bool>, ServerError> {
    let deleted = service(&state).delete(id, auth.user_id).await?;
    Ok(Json(deleted))
}

pub async fn update_server(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateMcpServerRequest>,
) -> Result<Json<McpServerView>, ServerError> {
    let record = service(&state).update(id, auth.user_id, body).await?;
    Ok(Json(record))
}

pub async fn connect_server(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<McpServerView>, ServerError> {
    let record = service(&state).connect(id, auth.user_id).await?;
    Ok(Json(record))
}

pub async fn disconnect_server(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<McpServerView>, ServerError> {
    let record = service(&state).disconnect(id, auth.user_id).await?;
    Ok(Json(record))
}

pub async fn restart_server(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<McpServerView>, ServerError> {
    let record = service(&state).restart(id, auth.user_id).await?;
    Ok(Json(record))
}

pub async fn get_server_status(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<McpServerStatusView>, ServerError> {
    let status = service(&state).status(id, auth.user_id).await?;
    Ok(Json(status))
}

pub async fn list_server_tools(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<McpToolView>>, ServerError> {
    let tools = service(&state).tools(id, auth.user_id).await?;
    Ok(Json(tools))
}
