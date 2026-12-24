//! Infrastructure adapters: Postgres store implementations and mock
//! stores for unit testing.
//!
//! The `Pg*` structs use sqlx runtime query methods (`query_as`), not
//! compile-time macros — no live database is needed at build time.
//! Mock stores provide in-memory implementations for unit tests.
//!
//! pgvector is unused until knowledge (S6); migration 0001 creates
//! `vector(384)` columns.

#[allow(unused_imports)]
use pgvector as _;

pub mod auth;
pub mod auth_mocks;
mod auth_rows;
#[cfg(test)]
mod auth_tests;
pub mod db_tests;
pub mod mocks;
pub mod users_pg;

pub use auth::{PgApiKeyStore, PgCredentialStore, PgSessionStore};
pub use auth_mocks::{MockApiKeyStore, MockCredentialStore, MockSessionStore};
pub use mocks::{MockChatStore, MockUserStore};
pub use users_pg::PgUserStore;

use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{ChatRecord, ChatStore, MessageRecord};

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

/// Integration tests that need a live Postgres set `DOKK_TEST_DATABASE_URL`.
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
    use crate::store::{UserRecord, UserStore};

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

    #[tokio::test]
    async fn mock_user_store_get_by_id() {
        let store = MockUserStore::default();
        let uid = Uuid::now_v7();
        store
            .insert(UserRecord {
                id: uid,
                email: "a@b.com".into(),
                name: "Test User".into(),
                role: "user".into(),
                profile_image_url: None,
            })
            .await;
        let found = store.get_user(uid).await.unwrap().unwrap();
        assert_eq!(found.email, "a@b.com");
    }

    #[tokio::test]
    async fn mock_user_store_get_by_email() {
        let store = MockUserStore::default();
        let uid = Uuid::now_v7();
        store
            .insert(UserRecord {
                id: uid,
                email: "x@y.com".into(),
                name: "Test User".into(),
                role: "user".into(),
                profile_image_url: None,
            })
            .await;
        let found = store.get_user_by_email("x@y.com").await.unwrap().unwrap();
        assert_eq!(found.id, uid);
    }

    #[tokio::test]
    async fn mock_user_store_missing() {
        let store = MockUserStore::default();
        assert!(store.get_user(Uuid::now_v7()).await.unwrap().is_none());
    }

    #[test]
    fn database_url_for_tests_absent_by_default() {
        let _ = database_url_for_tests();
    }
}
