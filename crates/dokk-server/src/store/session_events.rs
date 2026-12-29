//! Append-only session event log port (Wave 1). Events are durable facts the
//! agentic loop appends; model history is derived from them, never mutated.

#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::error::ServerError;

/// One durable session event (turn, step, tool-call, tool-result, approval, source).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionEventRecord {
    pub id: Uuid,
    pub session_id: Uuid,
    pub seq: i64,
    pub kind: String,
    pub payload: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

/// Append-only event log port. The adapter assigns the next monotonic `seq`
/// per session; callers never set it.
#[async_trait]
pub trait EventLogStore: Send + Sync {
    async fn append_event(
        &self,
        session_id: Uuid,
        kind: &str,
        payload: serde_json::Value,
    ) -> Result<SessionEventRecord, ServerError>;

    async fn list_events(
        &self,
        session_id: Uuid,
        after_seq: Option<i64>,
    ) -> Result<Vec<SessionEventRecord>, ServerError>;
}
