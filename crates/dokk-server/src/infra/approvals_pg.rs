//! Postgres adapter for [`ApprovalStore`] (table `pending_approvals`, migration 0005).
#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{ApprovalRecord, ApprovalStore};

#[derive(Debug, sqlx::FromRow)]
pub struct ApprovalRow {
    id: Uuid,
    session_id: Uuid,
    turn_id: Option<Uuid>,
    call_id: Option<String>,
    user_id: Uuid,
    tool_name: String,
    subject: Option<String>,
    state_token: Option<String>,
    status: String,
    decided_at: Option<DateTime<Utc>>,
    decided_by: Option<Uuid>,
    expires_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<ApprovalRow> for ApprovalRecord {
    fn from(r: ApprovalRow) -> Self {
        Self {
            id: r.id,
            session_id: r.session_id,
            turn_id: r.turn_id,
            call_id: r.call_id,
            user_id: r.user_id,
            tool_name: r.tool_name,
            subject: r.subject,
            state_token: r.state_token,
            status: r.status,
            decided_at: r.decided_at,
            decided_by: r.decided_by,
            expires_at: r.expires_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Clone)]
pub struct PgApprovalStore {
    pool: PgPool,
}

impl PgApprovalStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ApprovalStore for PgApprovalStore {
    async fn create_approval(
        &self,
        approval: ApprovalRecord,
    ) -> Result<ApprovalRecord, ServerError> {
        let row = sqlx::query_as::<_, ApprovalRow>(
            "INSERT INTO pending_approvals (id, session_id, turn_id, call_id, user_id, tool_name, subject, state_token, status, decided_at, decided_by, expires_at, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14) RETURNING id, session_id, turn_id, call_id, user_id, tool_name, subject, state_token, status, decided_at, decided_by, expires_at, created_at, updated_at",
        )
        .bind(approval.id)
        .bind(approval.session_id)
        .bind(approval.turn_id)
        .bind(&approval.call_id)
        .bind(approval.user_id)
        .bind(&approval.tool_name)
        .bind(&approval.subject)
        .bind(&approval.state_token)
        .bind(&approval.status)
        .bind(approval.decided_at)
        .bind(approval.decided_by)
        .bind(approval.expires_at)
        .bind(approval.created_at)
        .bind(approval.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.into())
    }

    async fn get_approval(&self, id: Uuid) -> Result<Option<ApprovalRecord>, ServerError> {
        let row = sqlx::query_as::<_, ApprovalRow>(
            "SELECT id, session_id, turn_id, call_id, user_id, tool_name, subject, state_token, status, decided_at, decided_by, expires_at, created_at, updated_at FROM pending_approvals WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn list_pending(&self, user_id: Uuid) -> Result<Vec<ApprovalRecord>, ServerError> {
        let rows = sqlx::query_as::<_, ApprovalRow>(
            "SELECT id, session_id, turn_id, call_id, user_id, tool_name, subject, state_token, status, decided_at, decided_by, expires_at, created_at, updated_at FROM pending_approvals WHERE user_id = $1 AND status = 'pending' ORDER BY created_at, id",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn decide_approval(
        &self,
        id: Uuid,
        status: &str,
        decided_by: Uuid,
    ) -> Result<Option<ApprovalRecord>, ServerError> {
        let row = sqlx::query_as::<_, ApprovalRow>(
            "UPDATE pending_approvals SET status = $2, decided_at = now(), decided_by = $3, updated_at = now() WHERE id = $1 AND status = 'pending' RETURNING id, session_id, turn_id, call_id, user_id, tool_name, subject, state_token, status, decided_at, decided_by, expires_at, created_at, updated_at",
        )
        .bind(id)
        .bind(status)
        .bind(decided_by)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn cancel_approval(&self, id: Uuid) -> Result<Option<ApprovalRecord>, ServerError> {
        let row = sqlx::query_as::<_, ApprovalRow>(
            "UPDATE pending_approvals SET status = 'cancelled', decided_at = now(), updated_at = now() WHERE id = $1 AND status = 'pending' RETURNING id, session_id, turn_id, call_id, user_id, tool_name, subject, state_token, status, decided_at, decided_by, expires_at, created_at, updated_at",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }
}
