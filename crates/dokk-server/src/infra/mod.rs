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
pub mod chats_mocks;
pub mod chats_pg;
pub(crate) mod chats_rows;
pub mod db_tests;
pub mod folders_mocks;
pub mod folders_pg;
pub mod mocks;
pub mod models_mocks;
pub mod models_pg;
pub mod pins_mocks;
pub mod pins_pg;
pub mod prompts_mocks;
pub mod prompts_pg;
pub(crate) mod prompts_rows;
pub mod tools_mocks;
pub mod tools_pg;
pub mod users_pg;

pub use auth::{PgApiKeyStore, PgCredentialStore, PgSessionStore};
pub use auth_mocks::{MockApiKeyStore, MockCredentialStore, MockSessionStore};
pub use chats_mocks::{MockChatStore, MockMessageStore};
pub use chats_pg::{PgChatStore, PgMessageStore};
pub use folders_mocks::MockFolderStore;
pub use folders_pg::PgFolderStore;
pub use mocks::MockUserStore;
pub use models_mocks::MockModelStore;
pub use models_pg::PgModelStore;
pub use pins_mocks::MockPinStore;
pub use pins_pg::PgPinStore;
pub use prompts_mocks::MockPromptStore;
pub use prompts_pg::PgPromptStore;
pub use tools_mocks::MockToolServerStore;
pub use tools_pg::PgToolServerStore;
pub use users_pg::PgUserStore;

/// Integration tests that need a live Postgres set `DOKK_TEST_DATABASE_URL`.
#[must_use]
pub fn database_url_for_tests() -> Option<String> {
    std::env::var("DOKK_TEST_DATABASE_URL").ok()
}

/// Store rows carry real FKs to users — PG tests insert a user row first.
#[cfg(test)]
pub(crate) async fn insert_test_user(pool: &sqlx::PgPool, id: uuid::Uuid) {
    sqlx::query("INSERT INTO users (id, email, name) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(format!("{id}@test.local"))
        .bind("PG Test User")
        .execute(pool)
        .await
        .expect("insert test user");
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
    use crate::store::{
        ChatListParams, ChatRecord, ChatStore, MessageRecord, MessageStore, ModelRecord,
        ModelStore, UserRecord, UserStore,
    };
    use chrono::Utc;
    use uuid::Uuid;

    // ── ChatStore mock tests ───────────────────────────────────────────

    #[tokio::test]
    async fn mock_chat_crud_roundtrip() {
        let store = MockChatStore::default();
        let uid = Uuid::now_v7();
        let cid = Uuid::now_v7();
        let now = Utc::now();
        let chat = ChatRecord {
            id: cid,
            user_id: uid,
            title: Some("hello".into()),
            chat: serde_json::json!({}),
            current_message_id: None,
            folder_id: None,
            share_id: None,
            archived_at: None,
            meta: None,
            created_at: now,
            updated_at: now,
        };
        let created = store.create_chat(chat.clone()).await.unwrap();
        assert_eq!(created.id, cid);
        let found = store.get_chat(cid).await.unwrap().unwrap();
        assert_eq!(found.title.as_deref(), Some("hello"));
        let listed = store
            .list_chats(
                uid,
                ChatListParams {
                    status: Some("all".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(listed.len(), 1);
        let deleted = store.delete_chat(cid).await.unwrap();
        assert!(deleted);
        assert!(store.get_chat(cid).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn mock_chat_missing_returns_none() {
        let store = MockChatStore::default();
        assert!(store.get_chat(Uuid::now_v7()).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn mock_chat_archive_and_pin() {
        let store = MockChatStore::default();
        let uid = Uuid::now_v7();
        let cid = Uuid::now_v7();
        let now = Utc::now();
        store
            .create_chat(ChatRecord {
                id: cid,
                user_id: uid,
                title: Some("test".into()),
                chat: serde_json::json!({}),
                current_message_id: None,
                folder_id: None,
                share_id: None,
                archived_at: None,
                meta: None,
                created_at: now,
                updated_at: now,
            })
            .await
            .unwrap();
        let archived = store.archive_chat(cid, true).await.unwrap().unwrap();
        assert!(archived.archived_at.is_some());
        let unarchived = store.archive_chat(cid, false).await.unwrap().unwrap();
        assert!(unarchived.archived_at.is_none());
        let toggled = store.toggle_pin(cid).await.unwrap().unwrap();
        let pinned = toggled
            .meta
            .as_ref()
            .and_then(|m| m.get("pinned")?.as_bool())
            .unwrap();
        assert!(pinned);
        let toggled2 = store.toggle_pin(cid).await.unwrap().unwrap();
        let unpinned = toggled2
            .meta
            .as_ref()
            .and_then(|m| m.get("pinned")?.as_bool())
            .unwrap();
        assert!(!unpinned);
    }

    #[tokio::test]
    async fn mock_chat_list_filters() {
        let store = MockChatStore::default();
        let uid = Uuid::now_v7();
        let now = Utc::now();
        for i in 0..5 {
            store
                .create_chat(ChatRecord {
                    id: Uuid::now_v7(),
                    user_id: uid,
                    title: Some(format!("chat {i}")),
                    chat: serde_json::json!({}),
                    current_message_id: None,
                    folder_id: None,
                    share_id: None,
                    archived_at: None,
                    meta: None,
                    created_at: now,
                    updated_at: now,
                })
                .await
                .unwrap();
        }
        let all = store
            .list_chats(
                uid,
                ChatListParams {
                    status: Some("all".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(all.len(), 5);
        let paged = store
            .list_chats(
                uid,
                ChatListParams {
                    page: Some(1),
                    limit: Some(2),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(paged.len(), 2);
    }

    #[tokio::test]
    async fn mock_chat_cross_user_ownership() {
        let store = MockChatStore::default();
        let uid_a = Uuid::now_v7();
        let uid_b = Uuid::now_v7();
        let now = Utc::now();
        store
            .create_chat(ChatRecord {
                id: Uuid::now_v7(),
                user_id: uid_a,
                title: Some("A's chat".into()),
                chat: serde_json::json!({}),
                current_message_id: None,
                folder_id: None,
                share_id: None,
                archived_at: None,
                meta: None,
                created_at: now,
                updated_at: now,
            })
            .await
            .unwrap();
        let a_list = store
            .list_chats(uid_a, ChatListParams::default())
            .await
            .unwrap();
        assert_eq!(a_list.len(), 1);
        let b_list = store
            .list_chats(uid_b, ChatListParams::default())
            .await
            .unwrap();
        assert_eq!(b_list, []);
    }

    // ── MessageStore mock tests ────────────────────────────────────────

    #[tokio::test]
    async fn mock_message_append_and_list() {
        let store = MockMessageStore::default();
        let cid = Uuid::now_v7();
        let mid = Uuid::now_v7();
        let now = Utc::now();
        store
            .append_message(MessageRecord {
                id: mid,
                chat_id: cid,
                user_id: None,
                parent_id: None,
                role: "user".into(),
                content: Some(serde_json::json!("hi")),
                output: None,
                model_id: None,
                files: None,
                sources: None,
                meta: None,
                usage: None,
                error: None,
                status_history: None,
                done: None,
                created_at: now,
                updated_at: now,
            })
            .await
            .unwrap();
        let msgs = store.list_messages(cid).await.unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].role, "user");
        let found = store.get_message(mid).await.unwrap().unwrap();
        assert_eq!(found.id, mid);
    }

    // ── ModelStore mock tests ──────────────────────────────────────────

    #[tokio::test]
    async fn mock_model_crud_roundtrip() {
        let store = MockModelStore::default();
        let uid = Uuid::now_v7();
        let now = Utc::now();
        let rec = ModelRecord {
            id: "test-model-1".into(),
            user_id: uid,
            base_model_id: Some("gpt-4".into()),
            name: "Test Model".into(),
            meta: None,
            params: None,
            is_active: true,
            created_at: now,
            updated_at: now,
        };
        store.create_model(rec).await.unwrap();
        let found = store.get_model("test-model-1").await.unwrap().unwrap();
        assert_eq!(found.name, "Test Model");
        let listed = store.list_models().await.unwrap();
        assert_eq!(listed.len(), 1);
        let toggled = store.toggle_model("test-model-1").await.unwrap().unwrap();
        assert!(!toggled.is_active);
        let gone = store.delete_model("test-model-1").await.unwrap();
        assert!(gone);
        assert!(store.get_model("test-model-1").await.unwrap().is_none());
    }

    #[tokio::test]
    async fn mock_model_missing_returns_none() {
        let store = MockModelStore::default();
        assert!(store.get_model("no-such-model").await.unwrap().is_none());
        assert!(!store.delete_model("no-such-model").await.unwrap());
    }

    // ── UserStore tests (existing) ─────────────────────────────────────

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
