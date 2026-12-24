#![allow(missing_docs, clippy::missing_errors_doc)]
//! Chat routes: pin, archive, children, folder, params, tags.
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;

use super::routes::chat_to_response;
use super::types::{ChatChildResponse, MoveToFolderRequest, UpdateParamsRequest, UpdateTagRequest};

pub async fn get_pin_status(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Option<bool>>, ServerError> {
    let chat = state
        .stores
        .chats
        .get_chat(id)
        .await?
        .ok_or_else(|| ServerError::NotFound("chat not found".into()))?;
    if chat.user_id != auth.user_id {
        return Err(ServerError::Forbidden("access denied".into()));
    }
    let pinned = chat.meta.as_ref().and_then(|m| m.get("pinned")?.as_bool());
    Ok(Json(pinned))
}

pub async fn toggle_pin(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, ServerError> {
    let chat = state
        .stores
        .chats
        .get_chat(id)
        .await?
        .ok_or_else(|| ServerError::NotFound("chat not found".into()))?;
    if chat.user_id != auth.user_id {
        return Err(ServerError::Forbidden("access denied".into()));
    }
    let result = state
        .stores
        .chats
        .toggle_pin(id)
        .await?
        .ok_or_else(|| ServerError::NotFound("chat not found".into()))?;
    Ok((StatusCode::OK, Json(chat_to_response(&result))))
}

pub async fn list_children(
    State(state): State<AppState>,
    _auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<ChatChildResponse>>, ServerError> {
    let _chat = state
        .stores
        .chats
        .get_chat(id)
        .await?
        .ok_or_else(|| ServerError::NotFound("chat not found".into()))?;
    let children = state.stores.chats.list_children(id).await?;
    let result: Vec<_> = children
        .iter()
        .map(|c| ChatChildResponse {
            id: c.id.to_string(),
            title: c.title.clone().unwrap_or_default(),
            child_type: "subagent".into(),
            status: "done".into(),
            created_at: c.created_at.timestamp(),
            due_at: None,
        })
        .collect();
    Ok(Json(result))
}

pub async fn move_to_folder(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<MoveToFolderRequest>,
) -> Result<impl IntoResponse, ServerError> {
    let chat = state
        .stores
        .chats
        .get_chat(id)
        .await?
        .ok_or_else(|| ServerError::NotFound("chat not found".into()))?;
    if chat.user_id != auth.user_id {
        return Err(ServerError::Forbidden("access denied".into()));
    }
    let folder = body
        .folder_id
        .as_deref()
        .map(Uuid::parse_str)
        .transpose()
        .map_err(|_| ServerError::InvalidRequest("invalid folder_id".into()))?;
    let result = state
        .stores
        .chats
        .set_folder(id, folder)
        .await?
        .ok_or_else(|| ServerError::NotFound("chat not found".into()))?;
    Ok((StatusCode::OK, Json(chat_to_response(&result))))
}

pub async fn update_params(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateParamsRequest>,
) -> Result<Json<serde_json::Value>, ServerError> {
    let existing = state
        .stores
        .chats
        .get_chat(id)
        .await?
        .ok_or_else(|| ServerError::NotFound("chat not found".into()))?;
    if existing.user_id != auth.user_id {
        return Err(ServerError::Forbidden("access denied".into()));
    }
    let mut updated = existing.clone();
    let mut chat_obj = updated.chat.clone();
    if let Some(chat_map) = chat_obj.as_object_mut() {
        let existing_params = chat_map
            .get("params")
            .cloned()
            .unwrap_or(serde_json::json!({}));
        let merged = merge_json(existing_params, body.params);
        chat_map["params"] = merged;
    }
    updated.chat = chat_obj.clone();
    let params = chat_obj
        .get("params")
        .cloned()
        .unwrap_or(serde_json::json!({}));
    state.stores.chats.update_chat(id, updated).await?;
    Ok(Json(params))
}

fn merge_json(existing: serde_json::Value, incoming: serde_json::Value) -> serde_json::Value {
    let serde_json::Value::Object(mut base) = existing else {
        return incoming;
    };
    if let serde_json::Value::Object(inc) = incoming {
        for (k, v) in inc {
            if v.is_null() {
                base.remove(&k);
            } else {
                base.insert(k, v);
            }
        }
    }
    serde_json::Value::Object(base)
}

pub async fn update_tag_color(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(_body): Json<UpdateTagRequest>,
) -> Result<Json<Vec<serde_json::Value>>, ServerError> {
    let chat = state
        .stores
        .chats
        .get_chat(id)
        .await?
        .ok_or_else(|| ServerError::NotFound("chat not found".into()))?;
    if chat.user_id != auth.user_id {
        return Err(ServerError::Forbidden("access denied".into()));
    }
    // Tag-colour update — basic stub: return existing tags from meta.
    let tags = chat
        .meta
        .as_ref()
        .and_then(|m| m.get("tags")?.as_array())
        .cloned()
        .unwrap_or_default();
    Ok(Json(tags))
}
