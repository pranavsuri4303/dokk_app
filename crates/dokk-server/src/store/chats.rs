#![allow(missing_docs)]
use async_trait::async_trait;
use uuid::Uuid;

pub use dokk_domain::chats::History;

#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageRecord {
    pub id: Uuid,
    pub chat_id: Uuid,
    pub user_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub role: String,
    pub content: serde_json::Value,
    pub done: Option<bool>,
}

#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: Option<String>,
    pub chat: serde_json::Value,
    pub current_message_id: Option<Uuid>,
}

#[async_trait]
pub trait ChatStore: Send + Sync {
    async fn get_chat(&self, id: Uuid) -> Result<Option<ChatRecord>, crate::error::ServerError>;
    async fn list_messages(
        &self,
        chat_id: Uuid,
    ) -> Result<Vec<MessageRecord>, crate::error::ServerError>;
    async fn get_message(
        &self,
        id: Uuid,
    ) -> Result<Option<MessageRecord>, crate::error::ServerError>;
}
