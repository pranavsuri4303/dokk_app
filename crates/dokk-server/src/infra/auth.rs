//! Postgres adapters and mock stores for credentials, sessions, and API
//! keys. The `Pg*` structs use sqlx runtime query methods (no compile-time
//! macros). Mock stores provide in-memory implementations for unit tests.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::auth_rows::{ApiKeyRow, CredentialRow, SessionRow, VersionRow};
use crate::error::ServerError;
use crate::store::{
    ApiKeyRecord, ApiKeyStore, CredentialRecord, CredentialStore, SessionRecord, SessionStore,
};

// ── Postgres CredentialStore ───────────────────────────────────────────

/// Postgres-backed [`CredentialStore`].
pub struct PgCredentialStore {
    pool: PgPool,
}

impl PgCredentialStore {
    /// Create a new [`PgCredentialStore`] backed by `pool`.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl CredentialStore for PgCredentialStore {
    async fn get_credential(&self, user_id: Uuid) -> Result<Option<CredentialRecord>, ServerError> {
        let row = sqlx::query_as::<_, CredentialRow>(
            "SELECT user_id, password_hash, version FROM credentials WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn upsert_credential(
        &self,
        user_id: Uuid,
        password_hash: &str,
    ) -> Result<i32, ServerError> {
        let row = sqlx::query_as::<_, VersionRow>(
            r"INSERT INTO credentials (user_id, password_hash, version)
               VALUES ($1, $2, 1)
               ON CONFLICT (user_id) DO UPDATE
               SET password_hash = EXCLUDED.password_hash,
                   version = credentials.version + 1
               RETURNING version",
        )
        .bind(user_id)
        .bind(password_hash)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.version)
    }

    async fn bump_version(&self, user_id: Uuid) -> Result<i32, ServerError> {
        let row = sqlx::query_as::<_, VersionRow>(
            "UPDATE credentials SET version = version + 1 WHERE user_id = $1 RETURNING version",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map_or(0, |r| r.version))
    }

    async fn get_version(&self, user_id: Uuid) -> Result<i32, ServerError> {
        let row =
            sqlx::query_as::<_, VersionRow>("SELECT version FROM credentials WHERE user_id = $1")
                .bind(user_id)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map_or(0, |r| r.version))
    }
}

// ── Postgres SessionStore ──────────────────────────────────────────────

/// Postgres-backed [`SessionStore`].
pub struct PgSessionStore {
    pool: PgPool,
}

impl PgSessionStore {
    /// Create a new [`PgSessionStore`] backed by `pool`.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SessionStore for PgSessionStore {
    async fn create_session(&self, record: SessionRecord) -> Result<SessionRecord, ServerError> {
        sqlx::query(
            r"INSERT INTO sessions (id, user_id, token_hash, refresh_token_hash,
               data, expires_at, created_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(record.id)
        .bind(record.user_id)
        .bind(&record.token_hash)
        .bind(&record.refresh_token_hash)
        .bind(&record.data)
        .bind(record.expires_at)
        .bind(record.created_at)
        .execute(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(record)
    }

    async fn get_session(&self, id: Uuid) -> Result<Option<SessionRecord>, ServerError> {
        let row = sqlx::query_as::<_, SessionRow>(
            "SELECT id, user_id, token_hash, refresh_token_hash, data, expires_at,
                    idle_timeout_sec, created_at
             FROM sessions WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn set_pkce_challenge(
        &self,
        id: Uuid,
        code_challenge: &str,
        redirect_uri: &str,
    ) -> Result<(), ServerError> {
        let data = serde_json::json!({
            "code_challenge": code_challenge,
            "redirect_uri": redirect_uri,
        });
        sqlx::query("UPDATE sessions SET data = data || $2 WHERE id = $1")
            .bind(id)
            .bind(&data)
            .execute(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(())
    }

    async fn set_code_hash(&self, id: Uuid, code_hash: &str) -> Result<(), ServerError> {
        let data = serde_json::json!({ "code_hash": code_hash });
        sqlx::query("UPDATE sessions SET data = data || $2 WHERE id = $1")
            .bind(id)
            .bind(&data)
            .execute(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(())
    }

    async fn set_user_id(
        &self,
        id: Uuid,
        user_id: Uuid,
        credential_version: i32,
    ) -> Result<(), ServerError> {
        let data = serde_json::json!({ "credential_version": credential_version });
        sqlx::query("UPDATE sessions SET user_id = $2, data = data || $3 WHERE id = $1")
            .bind(id)
            .bind(user_id)
            .bind(&data)
            .execute(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(())
    }

    async fn consume_code(
        &self,
        id: Uuid,
        code_hash: &str,
    ) -> Result<Option<SessionRecord>, ServerError> {
        // Atomically check code_hash matches and clear it (single-use guard).
        // Vendor: `sessions.py:162-172`.
        let row = sqlx::query_as::<_, SessionRow>(
            r"UPDATE sessions
               SET data = data - 'code_hash'
               WHERE id = $1
                 AND data->>'code_hash' = $2
               RETURNING id, user_id, token_hash, refresh_token_hash, data, expires_at,
                         idle_timeout_sec, created_at",
        )
        .bind(id)
        .bind(code_hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn activate_session(
        &self,
        id: Uuid,
        user_id: Uuid,
        token_hash: &str,
        refresh_token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<(), ServerError> {
        sqlx::query(
            r"UPDATE sessions
               SET user_id = $2, token_hash = $3, refresh_token_hash = $4,
                   expires_at = $5
               WHERE id = $1",
        )
        .bind(id)
        .bind(user_id)
        .bind(token_hash)
        .bind(refresh_token_hash)
        .bind(expires_at)
        .execute(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(())
    }

    async fn rotate_tokens(
        &self,
        id: Uuid,
        old_refresh_hash: &str,
        new_token_hash: &str,
        new_refresh_hash: &str,
        expires_at: DateTime<Utc>,
        _request_hash: Option<&str>,
    ) -> Result<Option<SessionRecord>, ServerError> {
        // Atomically replace tokens — the old refresh_hash must match.
        let row = sqlx::query_as::<_, SessionRow>(
            r"UPDATE sessions
               SET token_hash = $3, refresh_token_hash = $4, expires_at = $5
               WHERE id = $1 AND refresh_token_hash = $2
               RETURNING id, user_id, token_hash, refresh_token_hash, data, expires_at,
                         idle_timeout_sec, created_at",
        )
        .bind(id)
        .bind(old_refresh_hash)
        .bind(new_token_hash)
        .bind(new_refresh_hash)
        .bind(expires_at)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn revoke_session(&self, id: Uuid) -> Result<(), ServerError> {
        sqlx::query("DELETE FROM sessions WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(())
    }

    async fn get_session_by_token_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<SessionRecord>, ServerError> {
        let row = sqlx::query_as::<_, SessionRow>(
            "SELECT id, user_id, token_hash, refresh_token_hash, data, expires_at,
                    idle_timeout_sec, created_at
             FROM sessions WHERE token_hash = $1",
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }
}

// ── Postgres ApiKeyStore ───────────────────────────────────────────────

/// Postgres-backed [`ApiKeyStore`].
pub struct PgApiKeyStore {
    pool: PgPool,
}

impl PgApiKeyStore {
    /// Create a new [`PgApiKeyStore`] backed by `pool`.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ApiKeyStore for PgApiKeyStore {
    async fn create_key(&self, record: ApiKeyRecord) -> Result<ApiKeyRecord, ServerError> {
        sqlx::query(
            r"INSERT INTO api_keys (id, user_id, key_hash, hint, name,
               expires_at, last_used_at, revoked_at, created_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(record.id)
        .bind(record.user_id)
        .bind(&record.key_hash)
        .bind(&record.hint)
        .bind(&record.name)
        .bind(record.expires_at)
        .bind(record.last_used_at)
        .bind(record.revoked_at)
        .bind(record.created_at)
        .execute(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(record)
    }

    async fn get_key_by_hash(&self, key_hash: &str) -> Result<Option<ApiKeyRecord>, ServerError> {
        let row = sqlx::query_as::<_, ApiKeyRow>(
            r"SELECT id, user_id, key_hash, hint, name, expires_at,
                      last_used_at, revoked_at, created_at
               FROM api_keys WHERE key_hash = $1 AND revoked_at IS NULL
                 AND (expires_at IS NULL OR expires_at > now())",
        )
        .bind(key_hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn list_keys(&self, user_id: Uuid) -> Result<Vec<ApiKeyRecord>, ServerError> {
        let rows = sqlx::query_as::<_, ApiKeyRow>(
            r"SELECT id, user_id, key_hash, hint, name, expires_at,
                      last_used_at, revoked_at, created_at
               FROM api_keys WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn revoke_key(&self, id: Uuid) -> Result<(), ServerError> {
        sqlx::query("UPDATE api_keys SET revoked_at = now() WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(())
    }

    async fn touch_key(&self, id: Uuid) -> Result<(), ServerError> {
        sqlx::query("UPDATE api_keys SET last_used_at = now() WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(())
    }
}
