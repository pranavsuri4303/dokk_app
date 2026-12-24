//! Repository ports for the server application layer. Postgres adapters
//! live in [`crate::infra`]; mock stores for unit tests live there too.
//!
//! Domain types from [`dokk_domain`] are the canonical wire shapes;
//! store records are the persistence projection.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

// Re-export domain types used by the server application layer.
pub use dokk_domain::chats::History;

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

/// Persistence port for credential (password hash) aggregates.
///
/// Vendor reference: `models/auths.py:27-37`, `278-295`.
#[async_trait]
#[allow(clippy::missing_errors_doc)]
// Error type is ServerError — documented once at the trait level.
pub trait CredentialStore: Send + Sync {
    /// Look up a credential by user id. Returns `None` when the user has
    /// no password set (e.g. an OAuth-only account).
    async fn get_credential(
        &self,
        user_id: Uuid,
    ) -> Result<Option<CredentialRecord>, crate::error::ServerError>;

    /// Insert or update a password hash for a user (upsert on `user_id`).
    /// Returns the new `version` number (replaces OWUI `session_stamp` CAS).
    async fn upsert_credential(
        &self,
        user_id: Uuid,
        password_hash: &str,
    ) -> Result<i32, crate::error::ServerError>;

    /// Increment the `version` column and return the new value. Used to
    /// invalidate all existing sessions when a password changes.
    async fn bump_version(&self, user_id: Uuid) -> Result<i32, crate::error::ServerError>;

    /// Get the current `version` for a user's credential (0 = never set).
    async fn get_version(&self, user_id: Uuid) -> Result<i32, crate::error::ServerError>;
}

/// Credential row (one-to-one with users).
#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialRecord {
    pub user_id: Uuid,
    pub password_hash: String,
    pub version: i32,
}

// ── Sessions ────────────────────────────────────────────────────────────

/// Persistence port for PKCE session aggregates.
///
/// Vendor reference: `auth_sessions.py:11-44`; `utils/sessions.py`.
#[async_trait]
#[allow(clippy::missing_errors_doc)]
pub trait SessionStore: Send + Sync {
    /// Create a new pending PKCE session (pre-exchange).
    async fn create_session(
        &self,
        record: SessionRecord,
    ) -> Result<SessionRecord, crate::error::ServerError>;

    /// Look up a session by id.
    async fn get_session(
        &self,
        id: Uuid,
    ) -> Result<Option<SessionRecord>, crate::error::ServerError>;

    /// Store the code challenge and `redirect_uri` after a PKCE request
    /// (vendor `sessions.py:122-130` — no `code_hash` at this step).
    async fn set_pkce_challenge(
        &self,
        id: Uuid,
        code_challenge: &str,
        redirect_uri: &str,
    ) -> Result<(), crate::error::ServerError>;

    /// Persist SHA-256 of the minted `session_code` at authorize time
    /// (vendor `sessions.py:297` sets it atomically with `user_id`; `user_id`
    /// lands with S4/S5 browser auth). `consume_code` matches this hash.
    async fn set_code_hash(
        &self,
        id: Uuid,
        code_hash: &str,
    ) -> Result<(), crate::error::ServerError>;

    /// Consume the PKCE code (single-use guard): atomically verify
    /// `code_hash` matches and clear it so replay is impossible.
    /// Returns the session if the code was valid and unconsumed.
    async fn consume_code(
        &self,
        id: Uuid,
        code_hash: &str,
    ) -> Result<Option<SessionRecord>, crate::error::ServerError>;

    /// Promote a pending session to an authenticated session: set
    /// `user_id`, store token hashes, update expiry.
    async fn activate_session(
        &self,
        id: Uuid,
        user_id: Uuid,
        token_hash: &str,
        refresh_token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<(), crate::error::ServerError>;

    /// Rotate the session tokens: atomically replace `token_hash` and
    /// `refresh_token_hash` with new values. The old `refresh_token_hash`
    /// must match for the rotation to succeed. Returns the updated record.
    async fn rotate_tokens(
        &self,
        id: Uuid,
        old_refresh_hash: &str,
        new_token_hash: &str,
        new_refresh_hash: &str,
        expires_at: DateTime<Utc>,
        request_hash: Option<&str>,
    ) -> Result<Option<SessionRecord>, crate::error::ServerError>;

    /// Revoke a session (log out).
    async fn revoke_session(&self, id: Uuid) -> Result<(), crate::error::ServerError>;

    /// Look up a session by access-token hash (for request auth).
    async fn get_session_by_token_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<SessionRecord>, crate::error::ServerError>;
}

/// PKCE session row.
#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRecord {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub token_hash: Option<String>,
    pub refresh_token_hash: Option<String>,
    pub data: serde_json::Value,
    pub expires_at: DateTime<Utc>,
    pub idle_timeout_sec: Option<i32>,
    pub created_at: DateTime<Utc>,
}

// ── API keys ─────────────────────────────────────────────────────────────

/// Persistence port for API key aggregates.
///
/// Sk- keys are REST-only; never accepted on socket.io (rule 2).
/// SHA-256 hashed at rest (vendor `models/users.py:255,464`).
/// Dokk: multiple named keys per user + individual revocation + show-once.
#[async_trait]
#[allow(clippy::missing_errors_doc)]
pub trait ApiKeyStore: Send + Sync {
    /// Create an API key. `key_hash` is SHA-256 of the raw key. Returns
    /// the full record (id is new). The raw key is only returned at
    /// creation time — never stored in plaintext.
    async fn create_key(
        &self,
        record: ApiKeyRecord,
    ) -> Result<ApiKeyRecord, crate::error::ServerError>;

    /// Look up an API key by its SHA-256 hash.
    async fn get_key_by_hash(
        &self,
        key_hash: &str,
    ) -> Result<Option<ApiKeyRecord>, crate::error::ServerError>;

    /// List all non-revoked API keys for a user.
    async fn list_keys(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<ApiKeyRecord>, crate::error::ServerError>;

    /// Revoke an API key by id, setting `revoked_at`.
    async fn revoke_key(&self, id: Uuid) -> Result<(), crate::error::ServerError>;

    /// Update `last_used_at` on a key.
    async fn touch_key(&self, id: Uuid) -> Result<(), crate::error::ServerError>;
}

/// API key row. The raw key is NEVER stored — `key_hash` is SHA-256.
#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiKeyRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub key_hash: String,
    pub hint: Option<String>,
    pub name: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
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
