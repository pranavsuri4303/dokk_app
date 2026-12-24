//! sqlx row types for chats and messages tables.
#![allow(missing_docs)]
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::store::{ChatRecord, MessageRecord};

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct ChatRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: Option<String>,
    pub chat: serde_json::Value,
    pub current_message_id: Option<Uuid>,
    pub folder_id: Option<Uuid>,
    pub share_id: Option<Uuid>,
    pub archived_at: Option<DateTime<Utc>>,
    pub meta: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<ChatRow> for ChatRecord {
    fn from(r: ChatRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            title: r.title,
            chat: r.chat,
            current_message_id: r.current_message_id,
            folder_id: r.folder_id,
            share_id: r.share_id,
            archived_at: r.archived_at,
            meta: r.meta,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct MessageRow {
    pub id: Uuid,
    pub chat_id: Uuid,
    pub user_id: Option<Uuid>,
    pub parent_id: Option<Uuid>,
    pub role: String,
    pub content: Option<serde_json::Value>,
    pub output: Option<serde_json::Value>,
    pub model_id: Option<String>,
    pub files: Option<serde_json::Value>,
    pub sources: Option<serde_json::Value>,
    pub meta: Option<serde_json::Value>,
    pub usage: Option<serde_json::Value>,
    pub error: Option<serde_json::Value>,
    pub status_history: Option<serde_json::Value>,
    pub done: Option<bool>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<MessageRow> for MessageRecord {
    fn from(r: MessageRow) -> Self {
        Self {
            id: r.id,
            chat_id: r.chat_id,
            user_id: r.user_id,
            parent_id: r.parent_id,
            role: r.role,
            content: r.content,
            output: r.output,
            model_id: r.model_id,
            files: r.files,
            sources: r.sources,
            meta: r.meta,
            usage: r.usage,
            error: r.error,
            status_history: r.status_history,
            done: r.done,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}
