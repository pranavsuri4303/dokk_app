#![allow(missing_docs)]

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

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

#[async_trait]
pub trait SessionStore: Send + Sync {
    async fn create_session(
        &self,
        record: SessionRecord,
    ) -> Result<SessionRecord, crate::error::ServerError>;
    async fn get_session(
        &self,
        id: Uuid,
    ) -> Result<Option<SessionRecord>, crate::error::ServerError>;
    async fn set_pkce_challenge(
        &self,
        id: Uuid,
        code_challenge: &str,
        redirect_uri: &str,
    ) -> Result<(), crate::error::ServerError>;
    async fn set_code_hash(
        &self,
        id: Uuid,
        code_hash: &str,
    ) -> Result<(), crate::error::ServerError>;
    /// Bind the approving user to a pending PKCE session and stamp the
    /// credential version (Dokk analog of vendor `session_stamp`,
    /// `sessions.py:297` sets `user_id` atomically with `code_hash`).
    async fn set_user_id(
        &self,
        id: Uuid,
        user_id: Uuid,
        credential_version: i32,
    ) -> Result<(), crate::error::ServerError>;
    async fn consume_code(
        &self,
        id: Uuid,
        code_hash: &str,
    ) -> Result<Option<SessionRecord>, crate::error::ServerError>;
    async fn activate_session(
        &self,
        id: Uuid,
        user_id: Uuid,
        token_hash: &str,
        refresh_token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<(), crate::error::ServerError>;
    async fn rotate_tokens(
        &self,
        id: Uuid,
        old_refresh_hash: &str,
        new_token_hash: &str,
        new_refresh_hash: &str,
        expires_at: DateTime<Utc>,
        request_hash: Option<&str>,
    ) -> Result<Option<SessionRecord>, crate::error::ServerError>;
    async fn revoke_session(&self, id: Uuid) -> Result<(), crate::error::ServerError>;
    async fn get_session_by_token_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<SessionRecord>, crate::error::ServerError>;
}
