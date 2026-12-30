//! Non-destructive history-compaction port (Wave 2). A summary shadows a
//! range on the model-visible surface; the raw append-only history is never
//! deleted or rewritten.

#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::error::ServerError;

/// One committed compaction: the checkpoint that shadows a replaced range on
/// the model-visible surface. Raw history is untouched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactionRecord {
    pub id: Uuid,
    pub session_id: Uuid,
    /// Shadowed range (start/end surface positions) as a JSON value; `None`
    /// until the range-derivation lane lands.
    pub range_start: Option<serde_json::Value>,
    pub summary: String,
    pub model: Option<String>,
    pub token_count: Option<i32>,
    pub created_at: DateTime<Utc>,
}

#[async_trait]
pub trait CompactionStore: Send + Sync {
    async fn create(&self, record: CompactionRecord) -> Result<CompactionRecord, ServerError>;
    async fn list(&self, session_id: Uuid) -> Result<Vec<CompactionRecord>, ServerError>;
    async fn get(&self, id: Uuid) -> Result<Option<CompactionRecord>, ServerError>;
}
