//! Infrastructure adapters: Postgres store implementations and mock
//! stores for unit testing.
//!
//! # Postgres adapters
//!
//! The `Pg*` structs use sqlx runtime query methods (`query_as`), not
//! compile-time macros — no live database is needed at build time.
//!
//! # Mock stores
//!
//! The `Mock*` structs implement the store traits with simple in-memory
//! storage. Used by unit tests in [`crate::app`] and [`crate::error`].

use async_trait::async_trait;
use sqlx::PgPool;
use std::collections::HashMap;
use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{ChatRecord, ChatStore, MessageRecord, UserRecord, UserStore};

// ── Postgres UserStore ────────────────────────────────────────────────

/// Postgres-backed [`UserStore`].
pub struct PgUserStore {
    pool: PgPool,
}

impl PgUserStore {
    /// Create a new [`PgUserStore`] backed by `pool`.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl UserStore for PgUserStore {
    async fn get_user(&self, id: Uuid) -> Result<Option<UserRecord>, ServerError> {
        let row = sqlx::query_as::<_, UserRow>(
            "SELECT id, email, name, role, profile_image_url FROM users WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn get_user_by_email(&self, email: &str) -> Result<Option<UserRecord>, ServerError> {
        let row = sqlx::query_as::<_, UserRow>(
            "SELECT id, email, name, role, profile_image_url FROM users WHERE email = $1",
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }
}

// ── Postgres ChatStore ────────────────────────────────────────────────

/// Postgres-backed [`ChatStore`].
pub struct PgChatStore {
    pool: PgPool,
}

impl PgChatStore {
    /// Create a new [`PgChatStore`] backed by `pool`.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ChatStore for PgChatStore {
    async fn get_chat(&self, id: Uuid) -> Result<Option<ChatRecord>, ServerError> {
        let row = sqlx::query_as::<_, ChatRow>(
            "SELECT id, user_id, title, chat, current_message_id FROM chats WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn list_messages(&self, chat_id: Uuid) -> Result<Vec<MessageRecord>, ServerError> {
        let rows = sqlx::query_as::<_, MessageRow>(
            "SELECT id, chat_id, user_id, parent_id, role, content, done FROM messages WHERE chat_id = $1 ORDER BY created_at",
        )
        .bind(chat_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn get_message(&self, id: Uuid) -> Result<Option<MessageRecord>, ServerError> {
        let row = sqlx::query_as::<_, MessageRow>(
            "SELECT id, chat_id, user_id, parent_id, role, content, done FROM messages WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }
}

// ── Mock stores ───────────────────────────────────────────────────────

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

// ── sqlx row types (internal) ────────────────────────────────────────

#[derive(Debug, sqlx::FromRow)]
struct UserRow {
    id: Uuid,
    email: String,
    name: String,
    role: String,
    profile_image_url: Option<String>,
}

impl From<UserRow> for UserRecord {
    fn from(r: UserRow) -> Self {
        Self {
            id: r.id,
            email: r.email,
            name: r.name,
            role: r.role,
            profile_image_url: r.profile_image_url,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct ChatRow {
    id: Uuid,
    user_id: Uuid,
    title: Option<String>,
    chat: serde_json::Value,
    current_message_id: Option<Uuid>,
}

impl From<ChatRow> for ChatRecord {
    fn from(r: ChatRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            title: r.title,
            chat: r.chat,
            current_message_id: r.current_message_id,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct MessageRow {
    id: Uuid,
    chat_id: Uuid,
    user_id: Uuid,
    parent_id: Option<Uuid>,
    role: String,
    content: serde_json::Value,
    done: Option<bool>,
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
            done: r.done,
        }
    }
}

// ── DB integration test helpers ──────────────────────────────────────

/// Integration tests that need a live Postgres database must set
/// `DOKK_TEST_DATABASE_URL` to opt in. Tests behind this gate are
/// skipped when the env var is absent.
#[must_use]
pub fn database_url_for_tests() -> Option<String> {
    std::env::var("DOKK_TEST_DATABASE_URL").ok()
}

/// Skip DB integration tests when no database is configured.
#[macro_export]
macro_rules! require_db {
    () => {
        match $crate::infra::database_url_for_tests() {
            Some(url) => url,
            None => return,
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_user(id: &str, email: &str) -> UserRecord {
        UserRecord {
            id: Uuid::parse_str(id).unwrap(),
            email: email.to_string(),
            name: "Test User".to_string(),
            role: "user".to_string(),
            profile_image_url: None,
        }
    }

    #[tokio::test]
    async fn mock_user_store_get_by_id() {
        let store = MockUserStore::default();
        let uid = Uuid::now_v7();
        store.insert(make_user(&uid.to_string(), "a@b.com")).await;
        let found = store.get_user(uid).await.unwrap().unwrap();
        assert_eq!(found.email, "a@b.com");
    }

    #[tokio::test]
    async fn mock_user_store_get_by_email() {
        let store = MockUserStore::default();
        let uid = Uuid::now_v7();
        store.insert(make_user(&uid.to_string(), "x@y.com")).await;
        let found = store.get_user_by_email("x@y.com").await.unwrap().unwrap();
        assert_eq!(found.id, uid);
    }

    #[tokio::test]
    async fn mock_user_store_missing() {
        let store = MockUserStore::default();
        assert!(store.get_user(Uuid::now_v7()).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn mock_chat_store_get_chat() {
        let store = MockChatStore::default();
        let cid = Uuid::now_v7();
        store
            .insert_chat(ChatRecord {
                id: cid,
                user_id: Uuid::now_v7(),
                title: Some("hello".into()),
                chat: serde_json::json!({}),
                current_message_id: None,
            })
            .await;
        let found = store.get_chat(cid).await.unwrap().unwrap();
        assert_eq!(found.title.as_deref(), Some("hello"));
    }

    #[tokio::test]
    async fn mock_chat_store_list_messages() {
        let store = MockChatStore::default();
        let cid = Uuid::now_v7();
        store
            .insert_message(MessageRecord {
                id: Uuid::now_v7(),
                chat_id: cid,
                user_id: Uuid::now_v7(),
                parent_id: None,
                role: "user".into(),
                content: serde_json::json!("hi"),
                done: None,
            })
            .await;
        let msgs = store.list_messages(cid).await.unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].role, "user");
    }

    #[tokio::test]
    async fn mock_chat_store_missing() {
        let store = MockChatStore::default();
        assert!(store.get_chat(Uuid::now_v7()).await.unwrap().is_none());
    }

    #[test]
    fn database_url_for_tests_absent_by_default() {
        // In unit tests, DOKK_TEST_DATABASE_URL is typically not set.
        // This test just confirms the helper compiles and returns None.
        let url = database_url_for_tests();
        // Don't assert None because CI may set it — just check it compiles.
        let _ = url;
    }
}
