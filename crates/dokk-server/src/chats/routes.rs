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
use crate::store::{ChatListParams, ChatRecord, MessageRecord};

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

/// Build the Open WebUI-style `chat.history` DAG from persisted message rows
/// (`{messages: {id: node}, currentId}`; see `ChatHistory` in the contract).
/// Children are rebuilt from `parentId`; `currentId` falls back to the newest
/// message when the chat's `current_message_id` is absent or stale.
fn build_history(chat: &ChatRecord, messages: &[MessageRecord]) -> serde_json::Value {
    use std::collections::HashMap;

    use super::types::{HistoryMessage, HistoryResponse};

    let mut ordered: Vec<&MessageRecord> = messages.iter().collect();
    ordered.sort_by_key(|m| (m.created_at, m.id));

    let mut children: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    for message in &ordered {
        if let Some(parent) = message.parent_id {
            children.entry(parent).or_default().push(message.id);
        }
    }

    let mut nodes: HashMap<String, HistoryMessage> = HashMap::new();
    for message in &ordered {
        nodes.insert(
            message.id.to_string(),
            HistoryMessage {
                id: message.id.to_string(),
                parent_id: message.parent_id.map(|p| p.to_string()),
                children_ids: children
                    .get(&message.id)
                    .map(|ids| ids.iter().map(Uuid::to_string).collect())
                    .unwrap_or_default(),
                role: message.role.clone(),
                content: message
                    .content
                    .clone()
                    .unwrap_or_else(|| serde_json::Value::String(String::new())),
                timestamp: message.created_at.timestamp(),
                model: message.model_id.clone(),
                done: message.done,
            },
        );
    }

    let current_id = chat
        .current_message_id
        .filter(|id| nodes.contains_key(&id.to_string()))
        .or_else(|| ordered.last().map(|m| m.id))
        .map(|id| id.to_string());

    serde_json::to_value(HistoryResponse {
        current_id,
        messages: nodes,
    })
    .unwrap_or(serde_json::Value::Null)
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
    let messages = state.stores.messages.list_messages(chat.id).await?;
    let history = build_history(&chat, &messages);
    let mut response = chat_to_response(&chat);
    match response.chat.as_object_mut() {
        Some(object) => {
            object.insert("history".to_string(), history);
        }
        None => response.chat = serde_json::json!({ "history": history }),
    }
    Ok(Json(response))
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

#[cfg(test)]
mod tests {
    use chrono::{DateTime, Utc};

    use super::*;
    use crate::store::{ChatRecord, MessageRecord};

    fn chat_record(chat_id: Uuid, current: Option<Uuid>) -> ChatRecord {
        let now = Utc::now();
        ChatRecord {
            id: chat_id,
            user_id: Uuid::now_v7(),
            title: Some("History test".into()),
            chat: serde_json::json!({"timestamp": 1}),
            current_message_id: current,
            folder_id: None,
            share_id: None,
            archived_at: None,
            meta: None,
            created_at: now,
            updated_at: now,
        }
    }

    fn message(
        chat_id: Uuid,
        id: Uuid,
        parent: Option<Uuid>,
        role: &str,
        content: &str,
        secs: i64,
    ) -> MessageRecord {
        let at = DateTime::from_timestamp(1_800_000_000 + secs, 0).unwrap();
        MessageRecord {
            id,
            chat_id,
            user_id: None,
            parent_id: parent,
            role: role.to_string(),
            content: Some(serde_json::Value::String(content.to_string())),
            output: None,
            model_id: Some("aliyun:test".into()),
            files: None,
            sources: None,
            meta: None,
            usage: None,
            error: None,
            status_history: None,
            done: Some(true),
            created_at: at,
            updated_at: at,
        }
    }

    #[test]
    fn build_history_rebuilds_dag_children_and_current() {
        let chat_id = Uuid::now_v7();
        let user_id = Uuid::now_v7();
        let assistant_id = Uuid::now_v7();
        let chat = chat_record(chat_id, Some(assistant_id));
        let history = build_history(
            &chat,
            &[
                message(chat_id, user_id, None, "user", "hello", 0),
                message(chat_id, assistant_id, Some(user_id), "assistant", "hi", 1),
            ],
        );
        let user_key = user_id.to_string();
        let assistant_key = assistant_id.to_string();
        assert_eq!(history["currentId"], assistant_key);
        assert_eq!(
            history["messages"][&user_key]["childrenIds"],
            serde_json::json!([assistant_key])
        );
        assert_eq!(history["messages"][&assistant_key]["parentId"], user_key);
        assert_eq!(history["messages"][&assistant_key]["role"], "assistant");
        assert_eq!(history["messages"][&assistant_key]["content"], "hi");
        assert_eq!(
            history["messages"][&assistant_key]["timestamp"],
            1_800_000_001_i64
        );
        assert_eq!(history["messages"][&assistant_key]["done"], true);
        assert_eq!(history["messages"][&assistant_key]["model"], "aliyun:test");
    }

    #[test]
    fn build_history_falls_back_to_last_message_and_handles_empty() {
        let chat_id = Uuid::now_v7();
        let user_id = Uuid::now_v7();
        let assistant_id = Uuid::now_v7();
        let stale = chat_record(chat_id, Some(Uuid::now_v7()));
        let history = build_history(
            &stale,
            &[
                message(chat_id, user_id, None, "user", "q", 0),
                message(chat_id, assistant_id, Some(user_id), "assistant", "a", 1),
            ],
        );
        assert_eq!(history["currentId"], assistant_id.to_string());

        let empty = build_history(&chat_record(chat_id, None), &[]);
        assert_eq!(empty["currentId"], serde_json::Value::Null);
        assert_eq!(empty["messages"], serde_json::json!({}));
    }
}
