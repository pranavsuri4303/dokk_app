//! Postgres adapter for `ModelStore`.
#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{ModelRecord, ModelStore};

pub struct PgModelStore {
    pool: PgPool,
}

impl PgModelStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ModelStore for PgModelStore {
    async fn list_models(&self) -> Result<Vec<ModelRecord>, ServerError> {
        let rows = sqlx::query_as::<_, ModelRow>(
            r"SELECT id, user_id, base_model_id, name, meta, params, is_active,
                     created_at, updated_at
              FROM models ORDER BY updated_at DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn get_model(&self, id: &str) -> Result<Option<ModelRecord>, ServerError> {
        let row = sqlx::query_as::<_, ModelRow>(
            r"SELECT id, user_id, base_model_id, name, meta, params, is_active,
                     created_at, updated_at
              FROM models WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn create_model(&self, record: ModelRecord) -> Result<ModelRecord, ServerError> {
        sqlx::query(
            r"INSERT INTO models (id, user_id, base_model_id, name, meta, params,
               is_active, created_at, updated_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(&record.id)
        .bind(record.user_id)
        .bind(&record.base_model_id)
        .bind(&record.name)
        .bind(&record.meta)
        .bind(&record.params)
        .bind(record.is_active)
        .bind(record.created_at)
        .bind(record.updated_at)
        .execute(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(record)
    }

    async fn update_model(
        &self,
        id: &str,
        record: ModelRecord,
    ) -> Result<Option<ModelRecord>, ServerError> {
        let row = sqlx::query_as::<_, ModelRow>(
            r"UPDATE models SET name = $2, base_model_id = $3, meta = $4,
               params = $5, is_active = $6, updated_at = $7
             WHERE id = $1
             RETURNING id, user_id, base_model_id, name, meta, params,
                       is_active, created_at, updated_at",
        )
        .bind(id)
        .bind(&record.name)
        .bind(&record.base_model_id)
        .bind(&record.meta)
        .bind(&record.params)
        .bind(record.is_active)
        .bind(record.updated_at)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn delete_model(&self, id: &str) -> Result<bool, ServerError> {
        let result = sqlx::query("DELETE FROM models WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    }

    async fn toggle_model(&self, id: &str) -> Result<Option<ModelRecord>, ServerError> {
        let row = sqlx::query_as::<_, ModelRow>(
            r"UPDATE models SET is_active = NOT is_active, updated_at = now()
             WHERE id = $1
             RETURNING id, user_id, base_model_id, name, meta, params,
                       is_active, created_at, updated_at",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }
}

#[derive(Debug, sqlx::FromRow)]
struct ModelRow {
    id: String,
    user_id: Option<Uuid>,
    base_model_id: Option<String>,
    name: String,
    meta: Option<serde_json::Value>,
    params: Option<serde_json::Value>,
    is_active: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<ModelRow> for ModelRecord {
    fn from(r: ModelRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            base_model_id: r.base_model_id,
            name: r.name,
            meta: r.meta,
            params: r.params,
            is_active: r.is_active,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}
