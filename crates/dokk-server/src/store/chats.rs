#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

pub use dokk_domain::chats::History;

#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRecord {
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

#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageRecord {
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

#[allow(missing_docs)]
#[derive(Debug, Clone, Default)]
pub struct ChatListParams {
    pub page: Option<i64>,
    pub limit: Option<i64>,
    pub include_pinned: Option<bool>,
    pub include_folders: Option<bool>,
    pub sort_by: Option<String>,
    pub sort_dir: Option<String>,
    pub status: Option<String>,
}

#[async_trait]
pub trait ChatStore: Send + Sync {
    async fn create_chat(&self, chat: ChatRecord) -> Result<ChatRecord, crate::error::ServerError>;
    async fn list_chats(
        &self,
        user_id: Uuid,
        params: ChatListParams,
    ) -> Result<Vec<ChatRecord>, crate::error::ServerError>;
    async fn get_chat(&self, id: Uuid) -> Result<Option<ChatRecord>, crate::error::ServerError>;
    async fn update_chat(
        &self,
        id: Uuid,
        chat: ChatRecord,
    ) -> Result<Option<ChatRecord>, crate::error::ServerError>;
    async fn delete_chat(&self, id: Uuid) -> Result<bool, crate::error::ServerError>;
    async fn archive_chat(
        &self,
        id: Uuid,
        archived: bool,
    ) -> Result<Option<ChatRecord>, crate::error::ServerError>;
    async fn toggle_pin(&self, id: Uuid) -> Result<Option<ChatRecord>, crate::error::ServerError>;
    async fn set_folder(
        &self,
        id: Uuid,
        folder_id: Option<Uuid>,
    ) -> Result<Option<ChatRecord>, crate::error::ServerError>;
    async fn list_children(
        &self,
        parent_id: Uuid,
    ) -> Result<Vec<ChatRecord>, crate::error::ServerError>;
}

#[async_trait]
pub trait MessageStore: Send + Sync {
    async fn append_message(
        &self,
        msg: MessageRecord,
    ) -> Result<MessageRecord, crate::error::ServerError>;
    async fn list_messages(
        &self,
        chat_id: Uuid,
    ) -> Result<Vec<MessageRecord>, crate::error::ServerError>;
    async fn get_message(
        &self,
        id: Uuid,
    ) -> Result<Option<MessageRecord>, crate::error::ServerError>;
    async fn update_message(
        &self,
        id: Uuid,
        content: Option<serde_json::Value>,
        done: Option<bool>,
    ) -> Result<Option<MessageRecord>, crate::error::ServerError>;
}
