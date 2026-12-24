#![allow(missing_docs)]
use async_trait::async_trait;
use uuid::Uuid;

#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialRecord {
    pub user_id: Uuid,
    pub password_hash: String,
    pub version: i32,
}

#[async_trait]
pub trait CredentialStore: Send + Sync {
    async fn get_credential(
        &self,
        user_id: Uuid,
    ) -> Result<Option<CredentialRecord>, crate::error::ServerError>;
    async fn upsert_credential(
        &self,
        user_id: Uuid,
        password_hash: &str,
    ) -> Result<i32, crate::error::ServerError>;
    async fn bump_version(&self, user_id: Uuid) -> Result<i32, crate::error::ServerError>;
    async fn get_version(&self, user_id: Uuid) -> Result<i32, crate::error::ServerError>;
}
