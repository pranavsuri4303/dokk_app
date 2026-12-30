//! Postgres adapter for [`CompactionStore`] (table `compactions`, migration 0006).
#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{CompactionRecord, CompactionStore};

#[derive(Debug, sqlx::FromRow)]
pub struct CompactionRow {
    id: Uuid,
    session_id: Uuid,
    range_start: Option<serde_json::Value>,
    summary: String,
    model: Option<String>,
    token_count: Option<i32>,
    created_at: DateTime<Utc>,
}

impl From<CompactionRow> for CompactionRecord {
    fn from(r: CompactionRow) -> Self {
        Self {
            id: r.id,
            session_id: r.session_id,
            range_start: r.range_start,
            summary: r.summary,
            model: r.model,
            token_count: r.token_count,
            created_at: r.created_at,
        }
    }
}

#[derive(Clone)]
pub struct PgCompactionStore {
    pool: PgPool,
}

impl PgCompactionStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl CompactionStore for PgCompactionStore {
    async fn create(&self, record: CompactionRecord) -> Result<CompactionRecord, ServerError> {
        let row = sqlx::query_as::<_, CompactionRow>(
            "INSERT INTO compactions (id, session_id, range_start, summary, model, token_count, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id, session_id, range_start, summary, model, token_count, created_at",
        )
        .bind(record.id)
        .bind(record.session_id)
        .bind(&record.range_start)
        .bind(&record.summary)
        .bind(&record.model)
        .bind(record.token_count)
        .bind(record.created_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.into())
    }

    async fn list(&self, session_id: Uuid) -> Result<Vec<CompactionRecord>, ServerError> {
        let rows = sqlx::query_as::<_, CompactionRow>(
            "SELECT id, session_id, range_start, summary, model, token_count, created_at FROM compactions WHERE session_id = $1 ORDER BY created_at DESC, id DESC",
        )
        .bind(session_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn get(&self, id: Uuid) -> Result<Option<CompactionRecord>, ServerError> {
        let row = sqlx::query_as::<_, CompactionRow>(
            "SELECT id, session_id, range_start, summary, model, token_count, created_at FROM compactions WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }
}
