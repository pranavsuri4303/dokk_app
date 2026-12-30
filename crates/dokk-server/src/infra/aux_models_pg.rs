//! Postgres adapter for [`AuxModelStore`] (table `aux_model_prefs`, migration 0006).
#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{AuxModelPrefRecord, AuxModelStore};

#[derive(Debug, sqlx::FromRow)]
pub struct AuxModelPrefRow {
    id: Uuid,
    user_id: Uuid,
    task: String,
    model_route: Value,
    effort: Option<String>,
    updated_at: DateTime<Utc>,
}

impl From<AuxModelPrefRow> for AuxModelPrefRecord {
    fn from(row: AuxModelPrefRow) -> Self {
        Self {
            id: row.id,
            user_id: row.user_id,
            task: row.task,
            model_route: row.model_route,
            effort: row.effort,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Clone)]
pub struct PgAuxModelStore {
    pool: PgPool,
}

impl PgAuxModelStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AuxModelStore for PgAuxModelStore {
    async fn list(&self, user_id: Uuid) -> Result<Vec<AuxModelPrefRecord>, ServerError> {
        let rows = sqlx::query_as::<_, AuxModelPrefRow>(
            "SELECT id, user_id, task, model_route, effort, updated_at FROM aux_model_prefs WHERE user_id = $1 ORDER BY task, id",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn get(
        &self,
        user_id: Uuid,
        task: &str,
    ) -> Result<Option<AuxModelPrefRecord>, ServerError> {
        let row = sqlx::query_as::<_, AuxModelPrefRow>(
            "SELECT id, user_id, task, model_route, effort, updated_at FROM aux_model_prefs WHERE user_id = $1 AND task = $2",
        )
        .bind(user_id)
        .bind(task)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn upsert(
        &self,
        user_id: Uuid,
        task: &str,
        model_route: Value,
        effort: Option<&str>,
    ) -> Result<AuxModelPrefRecord, ServerError> {
        let row = sqlx::query_as::<_, AuxModelPrefRow>(
            "INSERT INTO aux_model_prefs (id, user_id, task, model_route, effort, updated_at) VALUES ($1, $2, $3, $4, $5, now()) ON CONFLICT (user_id, task) DO UPDATE SET model_route = EXCLUDED.model_route, effort = EXCLUDED.effort, updated_at = now() RETURNING id, user_id, task, model_route, effort, updated_at",
        )
        .bind(Uuid::now_v7())
        .bind(user_id)
        .bind(task)
        .bind(&model_route)
        .bind(effort)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.into())
    }
}
