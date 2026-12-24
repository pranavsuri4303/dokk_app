#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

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

#[async_trait]
pub trait ApiKeyStore: Send + Sync {
    async fn create_key(
        &self,
        record: ApiKeyRecord,
    ) -> Result<ApiKeyRecord, crate::error::ServerError>;
    async fn get_key_by_hash(
        &self,
        key_hash: &str,
    ) -> Result<Option<ApiKeyRecord>, crate::error::ServerError>;
    async fn list_keys(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<ApiKeyRecord>, crate::error::ServerError>;
    async fn revoke_key(&self, id: Uuid) -> Result<(), crate::error::ServerError>;
    async fn touch_key(&self, id: Uuid) -> Result<(), crate::error::ServerError>;
}
