//! HTTP request/response DTOs for the approvals surface.
#![allow(missing_docs)]

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::store::ApprovalRecord;

/// Client answer to a pending approval.
#[derive(Debug, Clone, Deserialize)]
pub struct DecideApprovalRequest {
    /// "allowed-once" | "rejected".
    pub outcome: String,
}

/// Client-visible approval projection.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalView {
    pub id: Uuid,
    pub session_id: Uuid,
    pub tool_name: String,
    pub subject: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
}

#[must_use]
pub fn view(record: &ApprovalRecord) -> ApprovalView {
    ApprovalView {
        id: record.id,
        session_id: record.session_id,
        tool_name: record.tool_name.clone(),
        subject: record.subject.clone(),
        status: record.status.clone(),
        created_at: record.created_at,
        expires_at: record.expires_at,
    }
}
