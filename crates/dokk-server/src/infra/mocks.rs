//! In-memory mock stores for the core ports ([`UserStore`], [`ChatStore`]).
//! Used by unit tests in [`crate::app`] and [`crate::error`]; auth mocks
//! live in [`super::auth_mocks`].

use async_trait::async_trait;
use std::collections::HashMap;
use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{ChatRecord, ChatStore, MessageRecord, UserRecord, UserStore};

/// In-memory mock [`UserStore`] for unit tests.
#[derive(Default)]
pub struct MockUserStore {
    users: AsyncMutex<HashMap<Uuid, UserRecord>>,
}

impl MockUserStore {
    /// Insert a user into the mock store (for test setup).
    pub async fn insert(&self, user: UserRecord) {
        self.users.lock().await.insert(user.id, user);
    }
}

#[async_trait]
impl UserStore for MockUserStore {
    async fn get_user(&self, id: Uuid) -> Result<Option<UserRecord>, ServerError> {
        Ok(self.users.lock().await.get(&id).cloned())
    }

    async fn get_user_by_email(&self, email: &str) -> Result<Option<UserRecord>, ServerError> {
        Ok(self
            .users
            .lock()
            .await
            .values()
            .find(|u| u.email == email)
            .cloned())
    }

    async fn create_user(&self, record: UserRecord) -> Result<UserRecord, ServerError> {
        let mut map = self.users.lock().await;
        if map.values().any(|u| u.email == record.email) {
            return Err(ServerError::Conflict("email already registered".into()));
        }
        map.insert(record.id, record.clone());
        Ok(record)
    }

    #[allow(clippy::cast_possible_wrap)]
    async fn count_users(&self) -> Result<i64, ServerError> {
        Ok(self.users.lock().await.len() as i64)
    }

    async fn update_user_role(&self, id: Uuid, role: &str) -> Result<(), ServerError> {
        if let Some(rec) = self.users.lock().await.get_mut(&id) {
            rec.role = role.to_string();
        }
        Ok(())
    }

    async fn list_users(&self) -> Result<Vec<UserRecord>, ServerError> {
        Ok(self.users.lock().await.values().cloned().collect())
    }
}

/// In-memory mock [`ChatStore`] for unit tests.
#[derive(Default)]
pub struct MockChatStore {
    chats: AsyncMutex<HashMap<Uuid, ChatRecord>>,
    messages: AsyncMutex<HashMap<Uuid, Vec<MessageRecord>>>,
}

impl MockChatStore {
    /// Insert a chat into the mock store (for test setup).
    pub async fn insert_chat(&self, chat: ChatRecord) {
        self.chats.lock().await.insert(chat.id, chat);
    }

    /// Insert a message into the mock store (for test setup).
    pub async fn insert_message(&self, msg: MessageRecord) {
        self.messages
            .lock()
            .await
            .entry(msg.chat_id)
            .or_default()
            .push(msg);
    }
}

#[async_trait]
impl ChatStore for MockChatStore {
    async fn get_chat(&self, id: Uuid) -> Result<Option<ChatRecord>, ServerError> {
        Ok(self.chats.lock().await.get(&id).cloned())
    }

    async fn list_messages(&self, chat_id: Uuid) -> Result<Vec<MessageRecord>, ServerError> {
        Ok(self
            .messages
            .lock()
            .await
            .get(&chat_id)
            .cloned()
            .unwrap_or_default())
    }

    async fn get_message(&self, id: Uuid) -> Result<Option<MessageRecord>, ServerError> {
        Ok(self
            .messages
            .lock()
            .await
            .values()
            .flatten()
            .find(|m| m.id == id)
            .cloned())
    }
}
