#![allow(missing_docs)]
//! MCP tool server CRUD routes (Dokk-native; contract: docs/api/domains/tools.json).
use axum::extract::{Path, State};
use axum::response::Json;
use chrono::Utc;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::store::{ToolServerPatch, ToolServerRecord};
use crate::tools::types::{CreateToolServerRequest, ToolServerResponse, UpdateToolServerRequest};

fn require_non_empty(field: &str, value: &str) -> Result<(), ServerError> {
    if value.trim().is_empty() {
        Err(ServerError::InvalidRequest(format!(
            "tool server {field} required"
        )))
    } else {
        Ok(())
    }
}

pub async fn list_tool_servers(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<ToolServerResponse>>, ServerError> {
    let servers = state.stores.tools.list_tool_servers(auth.user_id).await?;
    Ok(Json(servers.into_iter().map(Into::into).collect()))
}

pub async fn create_tool_server(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CreateToolServerRequest>,
) -> Result<Json<ToolServerResponse>, ServerError> {
    require_non_empty("name", &body.name)?;
    require_non_empty("url", &body.url)?;
    let now = Utc::now();
    let record = ToolServerRecord {
        id: Uuid::now_v7(),
        user_id: auth.user_id,
        name: body.name,
        url: body.url,
        config: body.config,
        created_at: now,
        updated_at: now,
    };
    let created = state.stores.tools.create_tool_server(record).await?;
    Ok(Json(created.into()))
}

pub async fn get_tool_server(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ToolServerResponse>, ServerError> {
    let server = state
        .stores
        .tools
        .get_tool_server(id, auth.user_id)
        .await?
        .ok_or_else(|| ServerError::NotFound("tool server not found".into()))?;
    Ok(Json(server.into()))
}

pub async fn update_tool_server(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateToolServerRequest>,
) -> Result<Json<ToolServerResponse>, ServerError> {
    if let Some(name) = &body.name {
        require_non_empty("name", name)?;
    }
    if let Some(url) = &body.url {
        require_non_empty("url", url)?;
    }
    let patch = ToolServerPatch {
        name: body.name,
        url: body.url,
        config: body.config,
    };
    let updated = state
        .stores
        .tools
        .update_tool_server(id, auth.user_id, patch)
        .await?;
    Ok(Json(updated.into()))
}

pub async fn delete_tool_server(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<bool>, ServerError> {
    let deleted = state
        .stores
        .tools
        .delete_tool_server(id, auth.user_id)
        .await?;
    if !deleted {
        return Err(ServerError::NotFound("tool server not found".into()));
    }
    Ok(Json(true))
}
