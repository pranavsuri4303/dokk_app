#![allow(missing_docs)]
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateToolServerRequest {
    pub name: String,
    pub url: String,
    pub config: Option<Value>,
}

#[derive(Debug, Default, Deserialize)]
pub struct UpdateToolServerRequest {
    pub name: Option<String>,
    pub url: Option<String>,
    pub config: Option<Value>,
}

#[derive(Debug, Serialize)]
pub struct ToolServerResponse {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub url: String,
    pub config: Option<Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<crate::store::ToolServerRecord> for ToolServerResponse {
    fn from(r: crate::store::ToolServerRecord) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            name: r.name,
            url: r.url,
            config: r.config,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}
