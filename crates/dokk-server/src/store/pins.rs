#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub resource_type: String,
    pub resource_id: Uuid,
    pub ordinal: i32,
    pub pinned_at: DateTime<Utc>,
}

#[async_trait]
pub trait PinStore: Send + Sync {
    async fn list_pins(
        &self,
        user_id: Uuid,
        resource_type: Option<&str>,
    ) -> Result<Vec<PinRecord>, crate::error::ServerError>;
    async fn create_pin(
        &self,
        user_id: Uuid,
        resource_type: &str,
        resource_id: Uuid,
    ) -> Result<PinRecord, crate::error::ServerError>;
    async fn delete_pin(
        &self,
        user_id: Uuid,
        resource_type: &str,
        resource_id: Uuid,
    ) -> Result<bool, crate::error::ServerError>;
}
