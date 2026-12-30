#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const CONNECTION_KINDS: &[&str] = &["openai", "ollama", "mcp", "acp"];

#[derive(Debug, Deserialize)]
pub struct CreateConnectionRequest {
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub config: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateConnectionRequest {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub config: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct ConnectionResponse {
    pub id: Uuid,
    pub user_id: Uuid,
    pub kind: String,
    pub url: String,
    pub config: Option<serde_json::Value>,
    pub has_key: bool,
    pub key_hint: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<crate::store::ConnectionRecord> for ConnectionResponse {
    fn from(r: crate::store::ConnectionRecord) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            kind: r.kind,
            url: r.url,
            config: r.config,
            has_key: r.key_hash.is_some(),
            key_hint: r.key_hint,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}
