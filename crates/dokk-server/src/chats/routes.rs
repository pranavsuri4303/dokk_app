#![allow(missing_docs, clippy::missing_errors_doc)]
//! Chat routes: list, pin list, create, get, update, delete.
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use chrono::Utc;
use serde::Deserialize;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::store::{ChatListParams, ChatRecord};

use super::types::{ChatListItem, ChatResponse, CreateChatRequest, UpdateChatRequest};

#[derive(Debug, Deserialize, Default)]
pub struct ListQuery {
    pub page: Option<i64>,
    pub limit: Option<i64>,
    pub include_pinned: Option<bool>,
    pub include_folders: Option<bool>,
    pub sort_by: Option<String>,
    pub sort_dir: Option<String>,
    pub status: Option<String>,
}

impl From<ListQuery> for ChatListParams {
    fn from(q: ListQuery) -> Self {
        Self {
            page: q.page,
            limit: q.limit,
            include_pinned: q.include_pinned,
            include_folders: q.include_folders,
            sort_by: q.sort_by,
            sort_dir: q.sort_dir,
            status: q.status,
        }
    }
}

fn chat_to_list_item(c: &ChatRecord) -> ChatListItem {
    ChatListItem {
        id: c.id.to_string(),
        title: c.title.clone().unwrap_or_default(),
        updated_at: c.updated_at.timestamp(),
        created_at: c.created_at.timestamp(),
        last_read_at: None,
        snippet: None,
        active: false,
        pending_approval: false,
        archived: c.archived_at.is_some(),
    }
}

pub(crate) fn chat_to_response(c: &ChatRecord) -> ChatResponse {
    ChatResponse {
        id: c.id.to_string(),
        user_id: c.user_id.to_string(),
        title: c.title.clone().unwrap_or_default(),
        chat: c.chat.clone(),
        updated_at: c.updated_at.timestamp(),
        created_at: c.created_at.timestamp(),
        share_id: c.share_id.map(|s| s.to_string()),
        archived: c.archived_at.is_some(),
        pinned: c.meta.as_ref().and_then(|m| m.get("pinned")?.as_bool()),
        meta: c.meta.clone(),
        folder_id: c.folder_id.map(|id| id.to_string()),
        current_message_id: c.current_message_id.map(|id| id.to_string()),
    }
}

pub async fn list_chats(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<ChatListItem>>, ServerError> {
    let chats = state
        .stores
        .chats
        .list_chats(auth.user_id, query.into())
        .await?;
    Ok(Json(chats.iter().map(chat_to_list_item).collect()))
}

pub async fn list_pinned(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<ChatListItem>>, ServerError> {
    let chats = state
        .stores
        .chats
        .list_chats(
            auth.user_id,
            ChatListParams {
                include_pinned: Some(true),
                status: Some("active".into()),
                ..Default::default()
            },
        )
        .await?;
    let pinned: Vec<_> = chats
        .iter()
        .filter(|c| c.meta.as_ref().and_then(|m| m.get("pinned")?.as_bool()) == Some(true))
        .map(chat_to_list_item)
        .collect();
    Ok(Json(pinned))
}

pub async fn create_chat(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CreateChatRequest>,
) -> Result<impl IntoResponse, ServerError> {
    let id = Uuid::now_v7();
    let now = Utc::now();
    let mut chat = body.chat;
    // Normalise: strip client-sent chat_id if any — server assigns.
    if let Some(obj) = chat.as_object_mut() {
        obj.remove("id");
    }
    let record = ChatRecord {
        id,
        user_id: auth.user_id,
        title: chat.get("title").and_then(|v| v.as_str()).map(String::from),
        chat,
        current_message_id: None,
        folder_id: body.folder_id.and_then(|s| Uuid::parse_str(&s).ok()),
        share_id: None,
        archived_at: None,
        meta: None,
        created_at: now,
        updated_at: now,
    };
    let created = state.stores.chats.create_chat(record).await?;
    Ok((StatusCode::OK, Json(chat_to_response(&created))))
}

pub async fn get_chat(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ChatResponse>, ServerError> {
    let chat = state
        .stores
        .chats
        .get_chat(id)
        .await?
        .ok_or_else(|| ServerError::NotFound("chat not found".into()))?;
    if chat.user_id != auth.user_id {
        return Err(ServerError::Forbidden("access denied".into()));
    }
    Ok(Json(chat_to_response(&chat)))
}

pub async fn update_chat(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateChatRequest>,
) -> Result<Json<ChatResponse>, ServerError> {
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
    updated.chat = body.chat;
    if let Some(t) = body.title {
        updated.title = Some(t);
    }
    updated.updated_at = Utc::now();
    let result = state
        .stores
        .chats
        .update_chat(id, updated)
        .await?
        .ok_or_else(|| ServerError::NotFound("chat not found".into()))?;
    Ok(Json(chat_to_response(&result)))
}

pub async fn delete_chat(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<bool>, ServerError> {
    let chat = state
        .stores
        .chats
        .get_chat(id)
        .await?
        .ok_or_else(|| ServerError::NotFound("chat not found".into()))?;
    if chat.user_id != auth.user_id {
        return Err(ServerError::Forbidden("access denied".into()));
    }
    let ok = state.stores.chats.delete_chat(id).await?;
    Ok(Json(ok))
}
