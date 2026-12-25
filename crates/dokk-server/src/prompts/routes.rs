#![allow(missing_docs, clippy::missing_errors_doc)]
use axum::extract::{Path, Query, State};
use axum::response::Json;
use axum::routing::{delete, get, post};
use axum::Router;
use chrono::Utc;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::prompts::types::{
    snapshot, HistoryQuery, PromptAccessResponse, PromptForm, PromptHistoryModel,
    PromptHistoryResponse, PromptMetadataForm, PromptResponse, PromptVersionUpdateForm,
};
use crate::store::{PromptHistoryRecord, PromptRecord};

const HISTORY_PAGE_SIZE: i64 = 20;

async fn owned_prompt(
    state: &AppState,
    id: Uuid,
    user_id: Uuid,
) -> Result<PromptRecord, ServerError> {
    match state.stores.prompts.get_prompt(id).await? {
        Some(p) if p.user_id == user_id => Ok(p),
        _ => Err(ServerError::NotFound("prompt not found".into())),
    }
}

// prompts.tags column is pending integrator DDL (migration 0001 has none).
fn reject_tags(tags: Option<&[String]>) -> Result<(), ServerError> {
    if tags.is_some_and(|t| !t.is_empty()) {
        return Err(ServerError::InvalidRequest(
            "prompt tags are not persisted yet".into(),
        ));
    }
    Ok(())
}

async fn command_taken(
    state: &AppState,
    user_id: Uuid,
    command: &str,
    exclude: Option<Uuid>,
) -> Result<bool, ServerError> {
    let existing = state
        .stores
        .prompts
        .get_prompt_by_command(user_id, command)
        .await?;
    Ok(existing.is_some_and(|p| Some(p.id) != exclude))
}

fn not_found_version() -> ServerError {
    ServerError::InvalidRequest("version not found for prompt".into())
}

pub async fn create_prompt(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<PromptForm>,
) -> Result<Json<PromptResponse>, ServerError> {
    if body.command.trim().is_empty() {
        return Err(ServerError::InvalidRequest("command required".into()));
    }
    reject_tags(body.tags.as_deref())?;
    if command_taken(&state, auth.user_id, &body.command, None).await? {
        return Err(ServerError::Conflict("command already taken".into()));
    }
    let data = body.data.unwrap_or_else(|| json!({}));
    let meta = body.meta.unwrap_or_else(|| json!({}));
    let initial = snapshot(&body.name, &body.content, &body.command, &data, &meta, &[]);
    let now = Utc::now();
    let record = PromptRecord {
        id: Uuid::now_v7(),
        user_id: auth.user_id,
        command: body.command,
        name: body.name,
        content: body.content,
        data,
        meta,
        is_active: true,
        version_id: None,
        created_at: now,
        updated_at: now,
    };
    let mut created = state.stores.prompts.create_prompt(record).await?;
    let entry = state
        .stores
        .prompts
        .create_history_entry(PromptHistoryRecord {
            id: Uuid::now_v7(),
            prompt_id: created.id,
            parent_id: None,
            snapshot: initial,
            user_id: auth.user_id,
            commit_message: Some(
                body.commit_message
                    .unwrap_or_else(|| "Initial version".into()),
            ),
            created_at: now,
        })
        .await?;
    created.version_id = Some(entry.id);
    let saved = state.stores.prompts.save_prompt(created).await?;
    Ok(Json((&saved).into()))
}

pub async fn list_prompts(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<PromptResponse>>, ServerError> {
    let prompts = state.stores.prompts.list_prompts(auth.user_id).await?;
    Ok(Json(prompts.iter().map(Into::into).collect()))
}

pub async fn get_prompt(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<PromptAccessResponse>, ServerError> {
    let prompt = owned_prompt(&state, id, auth.user_id).await?;
    Ok(Json(PromptAccessResponse::from(&prompt)))
}

pub async fn update_prompt(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<PromptForm>,
) -> Result<Json<PromptResponse>, ServerError> {
    let mut prompt = owned_prompt(&state, id, auth.user_id).await?;
    reject_tags(body.tags.as_deref())?;
    if body.command != prompt.command
        && command_taken(&state, auth.user_id, &body.command, Some(prompt.id)).await?
    {
        return Err(ServerError::Conflict("command already taken".into()));
    }
    let is_production = body.is_production.unwrap_or(true);
    let changed = prompt.name != body.name
        || prompt.command != body.command
        || prompt.content != body.content;
    let data = body.data.clone().unwrap_or_else(|| json!({}));
    let meta = body.meta.clone().unwrap_or_else(|| json!({}));
    let snap = snapshot(&body.name, &body.content, &body.command, &data, &meta, &[]);
    let now = Utc::now();
    prompt.command.clone_from(&body.command);
    if is_production {
        prompt.name.clone_from(&body.name);
        prompt.content.clone_from(&body.content);
        if let Some(d) = body.data {
            prompt.data = d;
        }
        if let Some(m) = body.meta {
            prompt.meta = m;
        }
    }
    prompt.updated_at = now;
    if changed {
        let parent_id = state
            .stores
            .prompts
            .latest_history_entry(prompt.id)
            .await?
            .map(|e| e.id);
        let entry = state
            .stores
            .prompts
            .create_history_entry(PromptHistoryRecord {
                id: Uuid::now_v7(),
                prompt_id: prompt.id,
                parent_id,
                snapshot: snap,
                user_id: auth.user_id,
                commit_message: body.commit_message,
                created_at: now,
            })
            .await?;
        if is_production {
            prompt.version_id = Some(entry.id);
        }
    }
    let saved = state.stores.prompts.save_prompt(prompt).await?;
    Ok(Json((&saved).into()))
}

pub async fn update_prompt_meta(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<PromptMetadataForm>,
) -> Result<Json<PromptResponse>, ServerError> {
    let mut prompt = owned_prompt(&state, id, auth.user_id).await?;
    reject_tags(body.tags.as_deref())?;
    if body.command != prompt.command
        && command_taken(&state, auth.user_id, &body.command, Some(prompt.id)).await?
    {
        return Err(ServerError::Conflict("command already taken".into()));
    }
    prompt.name = body.name;
    prompt.command = body.command;
    prompt.updated_at = Utc::now();
    let saved = state.stores.prompts.save_prompt(prompt).await?;
    Ok(Json((&saved).into()))
}

pub async fn set_prompt_version(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<PromptVersionUpdateForm>,
) -> Result<Json<PromptResponse>, ServerError> {
    let mut prompt = owned_prompt(&state, id, auth.user_id).await?;
    let version_id: Uuid = body.version_id.parse().map_err(|_| not_found_version())?;
    let entry = state
        .stores
        .prompts
        .get_history_entry(version_id)
        .await?
        .filter(|e| e.prompt_id == prompt.id)
        .ok_or_else(not_found_version)?;
    if let Some(s) = entry.snapshot.as_object() {
        if let Some(v) = s.get("name").and_then(Value::as_str) {
            prompt.name = v.to_string();
        }
        if let Some(v) = s.get("content").and_then(Value::as_str) {
            prompt.content = v.to_string();
        }
        if let Some(v) = s.get("data") {
            prompt.data = v.clone();
        }
        if let Some(v) = s.get("meta") {
            prompt.meta = v.clone();
        }
    }
    prompt.version_id = Some(entry.id);
    prompt.updated_at = Utc::now();
    let saved = state.stores.prompts.save_prompt(prompt).await?;
    Ok(Json((&saved).into()))
}

pub async fn toggle_prompt(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<PromptResponse>, ServerError> {
    let mut prompt = owned_prompt(&state, id, auth.user_id).await?;
    prompt.is_active = !prompt.is_active;
    prompt.updated_at = Utc::now();
    let saved = state.stores.prompts.save_prompt(prompt).await?;
    Ok(Json((&saved).into()))
}

pub async fn delete_prompt(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<bool>, ServerError> {
    let _ = owned_prompt(&state, id, auth.user_id).await?;
    let deleted = state.stores.prompts.delete_prompt(id, auth.user_id).await?;
    Ok(Json(deleted))
}

pub async fn list_history(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<Vec<PromptHistoryResponse>>, ServerError> {
    let prompt = owned_prompt(&state, id, auth.user_id).await?;
    let page = query.page.unwrap_or(0).max(0);
    let entries = state
        .stores
        .prompts
        .list_history(
            prompt.id,
            HISTORY_PAGE_SIZE,
            page.saturating_mul(HISTORY_PAGE_SIZE),
        )
        .await?;
    Ok(Json(entries.iter().map(Into::into).collect()))
}

pub async fn get_history_entry(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, history_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<PromptHistoryModel>, ServerError> {
    let prompt = owned_prompt(&state, id, auth.user_id).await?;
    let entry = state
        .stores
        .prompts
        .get_history_entry(history_id)
        .await?
        .filter(|e| e.prompt_id == prompt.id)
        .ok_or_else(|| ServerError::NotFound("history entry not found".into()))?;
    Ok(Json((&entry).into()))
}

pub async fn delete_history_entry(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, history_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<bool>, ServerError> {
    let prompt = owned_prompt(&state, id, auth.user_id).await?;
    if prompt.version_id == Some(history_id) {
        return Err(ServerError::InvalidRequest(
            "Cannot delete the active production version".into(),
        ));
    }
    if state
        .stores
        .prompts
        .delete_history_entry(history_id, prompt.id)
        .await?
    {
        Ok(Json(true))
    } else {
        Err(ServerError::NotFound("history entry not found".into()))
    }
}

fn not_implemented(op: &str) -> ServerError {
    ServerError::Internal(format!("NotImplemented: {op}"))
}

pub async fn stub_prompt_list(_auth: AuthUser) -> Result<Json<Value>, ServerError> {
    Err(not_implemented(
        "prompts list (search + access-grant batch)",
    ))
}

pub async fn stub_prompt_tags(_auth: AuthUser) -> Result<Json<Value>, ServerError> {
    Err(not_implemented("prompt tags (prompts.tags DDL pending)"))
}

pub async fn stub_prompt_owners(_auth: AuthUser) -> Result<Json<Value>, ServerError> {
    Err(not_implemented(
        "prompt owners (users join + access grants)",
    ))
}

pub async fn stub_prompt_access(_auth: AuthUser) -> Result<Json<Value>, ServerError> {
    Err(not_implemented(
        "prompt access update (access_grants store)",
    ))
}

pub async fn stub_prompt_diff(_auth: AuthUser) -> Result<Json<Value>, ServerError> {
    Err(not_implemented("prompt history diff (unified diff)"))
}

/// All `/api/v1/prompts` routes, for `build_router` to `.merge()`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/prompts/", get(list_prompts))
        .route("/api/v1/prompts", get(list_prompts))
        .route("/api/v1/prompts/tags", get(stub_prompt_tags))
        .route("/api/v1/prompts/owners", get(stub_prompt_owners))
        .route("/api/v1/prompts/list", get(stub_prompt_list))
        .route("/api/v1/prompts/create", post(create_prompt))
        .route("/api/v1/prompts/id/{prompt_id}", get(get_prompt))
        .route("/api/v1/prompts/id/{prompt_id}/update", post(update_prompt))
        .route(
            "/api/v1/prompts/id/{prompt_id}/update/meta",
            post(update_prompt_meta),
        )
        .route(
            "/api/v1/prompts/id/{prompt_id}/update/version",
            post(set_prompt_version),
        )
        .route(
            "/api/v1/prompts/id/{prompt_id}/access/update",
            post(stub_prompt_access),
        )
        .route("/api/v1/prompts/id/{prompt_id}/toggle", post(toggle_prompt))
        .route(
            "/api/v1/prompts/id/{prompt_id}/delete",
            delete(delete_prompt),
        )
        .route("/api/v1/prompts/id/{prompt_id}/history", get(list_history))
        .route(
            "/api/v1/prompts/id/{prompt_id}/history/diff",
            get(stub_prompt_diff),
        )
        .route(
            "/api/v1/prompts/id/{prompt_id}/history/{history_id}",
            get(get_history_entry).delete(delete_history_entry),
        )
}
