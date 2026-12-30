#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub kind: String,
    pub url: String,
    pub key_hash: Option<String>,
    pub key_ciphertext: Option<String>,
    pub key_hint: Option<String>,
    pub config: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[async_trait]
pub trait ConnectionStore: Send + Sync {
    async fn get_connection(
        &self,
        id: Uuid,
    ) -> Result<Option<ConnectionRecord>, crate::error::ServerError>;
    async fn get_connection_owned(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<ConnectionRecord>, crate::error::ServerError>;
    async fn list_connections(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<ConnectionRecord>, crate::error::ServerError>;
    async fn create_connection(
        &self,
        record: ConnectionRecord,
    ) -> Result<ConnectionRecord, crate::error::ServerError>;
    async fn update_connection(
        &self,
        record: ConnectionRecord,
    ) -> Result<ConnectionRecord, crate::error::ServerError>;
    async fn delete_connection(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<bool, crate::error::ServerError>;
    async fn check_connection_unique(
        &self,
        user_id: Uuid,
        kind: &str,
        url: &str,
        exclude_id: Option<Uuid>,
    ) -> Result<bool, crate::error::ServerError>;
}
