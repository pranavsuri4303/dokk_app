//! HTTP request/response DTOs for the compaction surface.
#![allow(missing_docs)]

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::store::CompactionRecord;

/// Optional manual-compaction selection. Omitted or empty means the default
/// useful-range selection (a later lane).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactionRequest {
    #[serde(default)]
    pub range: Option<CompactionRange>,
    #[serde(default)]
    pub retain_tail: bool,
}

/// Inclusive surface-position span to compact.
#[derive(Debug, Clone, Deserialize)]
pub struct CompactionRange {
    pub start: i64,
    pub end: i64,
}

/// Client-visible projection of one committed compaction summary.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactionSummary {
    pub id: Uuid,
    pub replaced_range: Option<serde_json::Value>,
    pub summary: String,
    pub omitted_seqs: Vec<i64>,
    pub model: Option<String>,
    pub token_count: Option<i32>,
    pub created_at: DateTime<Utc>,
}

/// Synchronous first-cut outcome: the placeholder compaction finished before
/// the 202 response. The async lifecycle (`idle` | `running` | `succeeded` |
/// `failed`) lands with the async-job lane; see
/// `docs/api/domains/compaction.json` `CompactionStatus.status`.
pub const STATUS_SUCCEEDED: &str = "succeeded";
/// No compaction has run for this session.
pub const STATUS_IDLE: &str = "idle";

/// Current compaction state for one session.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactionStatus {
    pub status: String,
    pub active_compaction_id: Option<Uuid>,
    pub last_summary: Option<CompactionSummary>,
    pub last_error: Option<String>,
    pub last_trigger: Option<String>,
    pub auto: bool,
}

#[must_use]
pub fn summary_view(record: &CompactionRecord) -> CompactionSummary {
    CompactionSummary {
        id: record.id,
        replaced_range: record.range_start.clone(),
        summary: record.summary.clone(),
        omitted_seqs: Vec::new(),
        model: record.model.clone(),
        token_count: record.token_count,
        created_at: record.created_at,
    }
}

#[must_use]
pub fn status_view(status: &str, last: Option<&CompactionRecord>) -> CompactionStatus {
    CompactionStatus {
        status: status.to_string(),
        active_compaction_id: None,
        last_summary: last.map(summary_view),
        last_error: None,
        last_trigger: last.map(|_| "manual".to_string()),
        auto: true,
    }
}
