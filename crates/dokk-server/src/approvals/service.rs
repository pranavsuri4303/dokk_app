//! Approval domain logic: durable pending approvals with single-use decisions.
//! Ownership is enforced here (the port's `decide_approval`/`cancel_approval`
//! take no caller id, so the handler must not bypass this service).
#![allow(missing_docs, clippy::missing_errors_doc, clippy::too_many_arguments)]

use std::sync::Arc;

use chrono::{Duration, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::error::ServerError;
use crate::realtime::emit::emit_user_notice;
use crate::store::{ApprovalRecord, ApprovalStore, RealtimeHandle};

/// Client outcome that allows a single execution.
pub const ALLOWED_ONCE: &str = "allowed-once";
/// Client outcome that rejects the call.
pub const REJECTED: &str = "rejected";

/// Durable-approval domain service.
pub struct ApprovalService {
    store: Arc<dyn ApprovalStore>,
    realtime: Arc<dyn RealtimeHandle>,
}

impl ApprovalService {
    #[must_use]
    pub fn new(store: Arc<dyn ApprovalStore>, realtime: Arc<dyn RealtimeHandle>) -> Self {
        Self { store, realtime }
    }

    /// Create a pending approval and notify the owner's user room.
    pub async fn request(
        &self,
        session_id: Uuid,
        turn_id: Option<Uuid>,
        call_id: Option<String>,
        user_id: Uuid,
        tool_name: &str,
        subject: Option<String>,
        state_token: Option<String>,
    ) -> Result<ApprovalRecord, ServerError> {
        let now = Utc::now();
        let record = self
            .store
            .create_approval(ApprovalRecord {
                id: Uuid::now_v7(),
                session_id,
                turn_id,
                call_id,
                user_id,
                tool_name: tool_name.to_string(),
                subject,
                state_token,
                status: "pending".to_string(),
                decided_at: None,
                decided_by: None,
                expires_at: Some(now + Duration::minutes(10)),
                created_at: now,
                updated_at: now,
            })
            .await?;
        let _ = emit_user_notice(
            self.realtime.as_ref(),
            user_id,
            "approval:request",
            Some(json!({
                "id": record.id,
                "session_id": record.session_id,
                "tool_name": record.tool_name,
                "subject": record.subject,
                "status": record.status,
            })),
        )
        .await;
        Ok(record)
    }

    /// Answer a pending approval (single-use; owner only).
    pub async fn decide(
        &self,
        id: Uuid,
        outcome: &str,
        decided_by: Uuid,
    ) -> Result<ApprovalRecord, ServerError> {
        let record = self
            .store
            .get_approval(id)
            .await?
            .ok_or_else(|| ServerError::NotFound("approval not found".into()))?;
        if record.user_id != decided_by {
            return Err(ServerError::Forbidden("not your approval".into()));
        }
        if record.status != "pending" {
            return Err(ServerError::Conflict("approval already decided".into()));
        }
        let status = match outcome {
            ALLOWED_ONCE => "allowed",
            REJECTED => "rejected",
            other => {
                return Err(ServerError::InvalidRequest(format!(
                    "invalid outcome: {other}"
                )))
            }
        };
        let updated = self
            .store
            .decide_approval(id, status, decided_by)
            .await?
            .ok_or_else(|| ServerError::Conflict("approval already decided".into()))?;
        super::bus::bus().notify(
            id,
            if status == "allowed" {
                super::bus::ApprovalDecision::Allowed
            } else {
                super::bus::ApprovalDecision::Rejected
            },
        );
        let _ = emit_user_notice(
            self.realtime.as_ref(),
            decided_by,
            "approval:decided",
            Some(json!({ "id": updated.id, "status": updated.status })),
        )
        .await;
        Ok(updated)
    }

    pub async fn list_pending(&self, user_id: Uuid) -> Result<Vec<ApprovalRecord>, ServerError> {
        self.store.list_pending(user_id).await
    }

    /// Withdraw a still-pending approval (owner only).
    pub async fn cancel(&self, id: Uuid, user_id: Uuid) -> Result<ApprovalRecord, ServerError> {
        let record = self
            .store
            .get_approval(id)
            .await?
            .ok_or_else(|| ServerError::NotFound("approval not found".into()))?;
        if record.user_id != user_id {
            return Err(ServerError::Forbidden("not your approval".into()));
        }
        if record.status != "pending" {
            return Err(ServerError::Conflict("approval already decided".into()));
        }
        let cancelled = self
            .store
            .cancel_approval(id)
            .await?
            .ok_or_else(|| ServerError::Conflict("approval already decided".into()))?;
        super::bus::bus().notify(id, super::bus::ApprovalDecision::Cancelled);
        Ok(cancelled)
    }
}
