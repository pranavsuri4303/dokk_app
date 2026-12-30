#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRecord {
    pub id: String,
    pub user_id: Option<Uuid>,
    pub base_model_id: Option<String>,
    pub name: String,
    pub meta: Option<serde_json::Value>,
    pub params: Option<serde_json::Value>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[async_trait]
pub trait ModelStore: Send + Sync {
    async fn list_models(&self) -> Result<Vec<ModelRecord>, crate::error::ServerError>;
    async fn get_model(&self, id: &str) -> Result<Option<ModelRecord>, crate::error::ServerError>;
    async fn create_model(
        &self,
        record: ModelRecord,
    ) -> Result<ModelRecord, crate::error::ServerError>;
    async fn update_model(
        &self,
        id: &str,
        record: ModelRecord,
    ) -> Result<Option<ModelRecord>, crate::error::ServerError>;
    async fn delete_model(&self, id: &str) -> Result<bool, crate::error::ServerError>;
    async fn toggle_model(
        &self,
        id: &str,
    ) -> Result<Option<ModelRecord>, crate::error::ServerError>;
}
