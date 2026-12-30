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

pub mod approvals_mocks;
pub mod approvals_pg;
#[cfg(test)]
mod approvals_pg_tests;
pub mod auth;
pub mod auth_mocks;
mod auth_rows;
#[cfg(test)]
mod auth_tests;
pub mod aux_models_mocks;
pub mod aux_models_pg;
#[cfg(test)]
mod aux_models_pg_tests;
pub mod chats_mocks;
pub mod chats_pg;
pub(crate) mod chats_rows;
pub mod compaction_mocks;
pub mod compaction_pg;
#[cfg(test)]
mod compaction_pg_tests;
pub mod configs_mocks;
pub mod configs_pg;
pub mod connections_mocks;
pub mod connections_pg;
pub mod db_tests;
pub mod files_mocks;
pub mod files_pg;
mod files_rows;
pub mod folders_mocks;
pub mod folders_pg;
pub mod groups_mocks;
#[cfg(test)]
pub(crate) mod groups_mocks_tests;
pub mod groups_pg;
#[cfg(test)]
pub(crate) mod groups_pg_tests;
pub(crate) mod groups_rows;
pub mod knowledge_chunks_mocks;
pub mod knowledge_chunks_pg;
pub mod knowledge_mocks;
pub mod knowledge_pg;
mod knowledge_rows;
pub mod mcp_mocks;
pub mod mcp_pg;
#[cfg(test)]
mod mcp_pg_tests;
pub mod mocks;
pub mod models_mocks;
pub mod models_pg;
pub mod pins_mocks;
pub mod pins_pg;
pub mod prompts_mocks;
pub mod prompts_pg;
pub(crate) mod prompts_rows;
pub mod realtime_mocks;
pub mod search_mocks;
#[cfg(test)]
mod search_mocks_tests;
pub mod search_pg;
#[cfg(test)]
mod search_pg_tests;
pub mod session_events_mocks;
pub mod session_events_pg;
pub mod tools_mocks;
pub mod tools_pg;
pub mod users_pg;
pub mod workspaces_mocks;
pub mod workspaces_pg;
#[cfg(test)]
mod workspaces_pg_tests;

pub use approvals_mocks::MockApprovalStore;
pub use approvals_pg::PgApprovalStore;
pub use auth::{PgApiKeyStore, PgCredentialStore, PgSessionStore};
pub use auth_mocks::{MockApiKeyStore, MockCredentialStore, MockSessionStore};
pub use aux_models_mocks::MockAuxModelStore;
pub use aux_models_pg::PgAuxModelStore;
pub use chats_mocks::{MockChatStore, MockMessageStore};
pub use chats_pg::{PgChatStore, PgMessageStore};
pub use compaction_mocks::MockCompactionStore;
pub use compaction_pg::PgCompactionStore;
pub use configs_mocks::MockConfigStore;
pub use configs_pg::PgConfigStore;
pub use connections_mocks::MockConnectionStore;
pub use connections_pg::PgConnectionStore;
pub use files_mocks::MockFileStore;
pub use files_pg::PgFileStore;
pub use folders_mocks::MockFolderStore;
pub use folders_pg::PgFolderStore;
pub use groups_mocks::{MockAccessGrantStore, MockGroupStore};
pub use groups_pg::{PgAccessGrantStore, PgGroupStore};
pub use knowledge_chunks_mocks::MockKnowledgeChunkStore;
pub use knowledge_chunks_pg::PgKnowledgeChunkStore;
pub use knowledge_mocks::MockKnowledgeStore;
pub use knowledge_pg::PgKnowledgeStore;
pub use mcp_mocks::MockMcpServerStore;
pub use mcp_pg::PgMcpServerStore;
pub use mocks::MockUserStore;
pub use models_mocks::MockModelStore;
pub use models_pg::PgModelStore;
pub use pins_mocks::MockPinStore;
pub use pins_pg::PgPinStore;
pub use prompts_mocks::MockPromptStore;
pub use prompts_pg::PgPromptStore;
pub use realtime_mocks::MockRealtimeHandle;
pub use search_mocks::MockSessionSearchStore;
pub use search_pg::PgSessionSearchStore;
pub use session_events_mocks::MockEventLogStore;
pub use session_events_pg::PgEventLogStore;
pub use tools_mocks::MockToolServerStore;
pub use tools_pg::PgToolServerStore;
pub use users_pg::PgUserStore;
pub use workspaces_mocks::MockWorkspaceStore;
pub use workspaces_pg::PgWorkspaceStore;

/// Integration tests that need a live Postgres set `DOKK_TEST_DATABASE_URL`.
#[must_use]
pub fn database_url_for_tests() -> Option<String> {
    std::env::var("DOKK_TEST_DATABASE_URL").ok()
}

/// Connect + apply migrations. Every PG test module must start here so
/// parallel tests on a fresh CI database never race the schema
/// (sqlx advisory-locks migrate!; up-to-date runs are cheap).
#[cfg(test)]
pub(crate) async fn migrated_test_pool(url: &str) -> sqlx::PgPool {
    let pool = sqlx::PgPool::connect(url).await.expect("connect test db");
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("migrate");
    pool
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
mod mock_store_tests;
