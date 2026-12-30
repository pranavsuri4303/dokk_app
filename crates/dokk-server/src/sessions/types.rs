//! HTTP view types for the sessions read surface.
#![allow(missing_docs)]

use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::store::SessionEventRecord;

/// One durable session event as read by a client.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionEventView {
    pub id: Uuid,
    pub session_id: Uuid,
    pub seq: i64,
    pub kind: String,
    pub payload: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

/// One cursor page of a session's append-only event log.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionEventsView {
    pub events: Vec<SessionEventView>,
    /// Cursor to pass as `after_seq` for the next read; `null` when the
    /// session has no events yet.
    pub next_seq: Option<i64>,
}

#[must_use]
pub fn event_view(record: &SessionEventRecord) -> SessionEventView {
    SessionEventView {
        id: record.id,
        session_id: record.session_id,
        seq: record.seq,
        kind: record.kind.clone(),
        payload: record.payload.clone(),
        created_at: record.created_at,
    }
}
