//! Per-task auxiliary model preference port (Wave 2, table `aux_model_prefs`).
//! One row per `(user_id, task)`; tasks are the contract `AuxModelTask` ids.

#![allow(missing_docs)]

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use crate::error::ServerError;

/// One user's persisted route override for one auxiliary task.
#[derive(Debug, Clone, PartialEq)]
pub struct AuxModelPrefRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub task: String,
    /// Wire `model` selection; `{}` means follow the task's declared default.
    pub model_route: Value,
    pub effort: Option<String>,
    pub updated_at: DateTime<Utc>,
}

#[async_trait]
pub trait AuxModelStore: Send + Sync {
    async fn list(&self, user_id: Uuid) -> Result<Vec<AuxModelPrefRecord>, ServerError>;

    async fn get(
        &self,
        user_id: Uuid,
        task: &str,
    ) -> Result<Option<AuxModelPrefRecord>, ServerError>;

    /// Insert or overwrite the single row for `(user_id, task)`.
    async fn upsert(
        &self,
        user_id: Uuid,
        task: &str,
        model_route: Value,
        effort: Option<&str>,
    ) -> Result<AuxModelPrefRecord, ServerError>;
}
