//! Durable pending-approval port (Wave 1). Approvals are exact-call +
//! state-token + single-use (NOCA five controls); DSH keeps them process-local,
//! Dokk persists them so a client can answer across reconnects.

#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::error::ServerError;

/// A durable, client-answerable approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalRecord {
    pub id: Uuid,
    pub session_id: Uuid,
    pub turn_id: Option<Uuid>,
    pub call_id: Option<String>,
    pub user_id: Uuid,
    pub tool_name: String,
    pub subject: Option<String>,
    pub state_token: Option<String>,
    /// "pending" | "allowed" | "rejected" | "cancelled".
    pub status: String,
    pub decided_at: Option<DateTime<Utc>>,
    pub decided_by: Option<Uuid>,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[async_trait]
pub trait ApprovalStore: Send + Sync {
    async fn create_approval(
        &self,
        approval: ApprovalRecord,
    ) -> Result<ApprovalRecord, ServerError>;

    async fn get_approval(&self, id: Uuid) -> Result<Option<ApprovalRecord>, ServerError>;

    async fn list_pending(&self, user_id: Uuid) -> Result<Vec<ApprovalRecord>, ServerError>;

    async fn decide_approval(
        &self,
        id: Uuid,
        status: &str,
        decided_by: Uuid,
    ) -> Result<Option<ApprovalRecord>, ServerError>;

    async fn cancel_approval(&self, id: Uuid) -> Result<Option<ApprovalRecord>, ServerError>;
}
