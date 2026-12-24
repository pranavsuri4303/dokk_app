//! Repository ports for the server application layer. Postgres adapters
//! live in [`crate::infra`]; mock stores for unit tests live there too.

use async_trait::async_trait;
use uuid::Uuid;

/// User aggregate visible to the store layer.
#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRecord {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub role: String,
    pub profile_image_url: Option<String>,
}

/// Persistence port for user aggregates.
#[async_trait]
pub trait UserStore: Send + Sync {
    /// Look up a user by id.
    async fn get_user(&self, id: Uuid) -> Result<Option<UserRecord>, crate::error::ServerError>;
    /// Look up a user by email.
    async fn get_user_by_email(
        &self,
        email: &str,
    ) -> Result<Option<UserRecord>, crate::error::ServerError>;
}

/// Message node in the normalized chat DAG.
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

/// Chat aggregate visible to the store layer.
#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: Option<String>,
    pub chat: serde_json::Value,
    pub current_message_id: Option<Uuid>,
}

/// Persistence port for chat aggregates.
#[async_trait]
pub trait ChatStore: Send + Sync {
    /// Look up a chat by id.
    async fn get_chat(&self, id: Uuid) -> Result<Option<ChatRecord>, crate::error::ServerError>;
    /// List all messages in a chat, ordered by creation time.
    async fn list_messages(
        &self,
        chat_id: Uuid,
    ) -> Result<Vec<MessageRecord>, crate::error::ServerError>;
    /// Fetch a single message by id.
    async fn get_message(
        &self,
        id: Uuid,
    ) -> Result<Option<MessageRecord>, crate::error::ServerError>;
}
