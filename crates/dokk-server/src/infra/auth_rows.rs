//! sqlx row types for the auth Postgres adapters (internal).
//! Column shapes mirror migration 0001 (`credentials`, `sessions`,
//! `api_keys`); `From` impls project rows onto the store records.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::store::{ApiKeyRecord, CredentialRecord, SessionRecord};

#[derive(Debug, sqlx::FromRow)]
pub(super) struct CredentialRow {
    pub user_id: Uuid,
    pub password_hash: String,
    pub version: i32,
}

impl From<CredentialRow> for CredentialRecord {
    fn from(r: CredentialRow) -> Self {
        Self {
            user_id: r.user_id,
            password_hash: r.password_hash,
            version: r.version,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub(super) struct VersionRow {
    pub version: i32,
}

#[derive(Debug, sqlx::FromRow)]
pub(super) struct SessionRow {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub token_hash: Option<String>,
    pub refresh_token_hash: Option<String>,
    pub data: Option<serde_json::Value>,
    pub expires_at: DateTime<Utc>,
    pub idle_timeout_sec: Option<i32>,
    pub created_at: DateTime<Utc>,
}

impl From<SessionRow> for SessionRecord {
    fn from(r: SessionRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            token_hash: r.token_hash,
            refresh_token_hash: r.refresh_token_hash,
            // NULL data projects to an empty object so later `data || $1`
            // jsonb merges stay object-shaped.
            data: r.data.unwrap_or_else(|| serde_json::json!({})),
            expires_at: r.expires_at,
            idle_timeout_sec: r.idle_timeout_sec,
            created_at: r.created_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub(super) struct ApiKeyRow {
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

impl From<ApiKeyRow> for ApiKeyRecord {
    fn from(r: ApiKeyRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            key_hash: r.key_hash,
            hint: r.hint,
            name: r.name,
            expires_at: r.expires_at,
            last_used_at: r.last_used_at,
            revoked_at: r.revoked_at,
            created_at: r.created_at,
        }
    }
}
