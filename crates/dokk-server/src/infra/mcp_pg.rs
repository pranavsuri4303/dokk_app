//! Postgres adapter for [`McpServerStore`] (table `mcp_servers`, migration 0006).
#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{McpServerPatch, McpServerRecord, McpServerStore};

#[derive(Debug, sqlx::FromRow)]
pub struct McpServerRow {
    id: Uuid,
    user_id: Uuid,
    name: String,
    transport: String,
    command: Option<String>,
    args: Option<Value>,
    env: Option<Value>,
    cwd: Option<String>,
    url: Option<String>,
    enabled: bool,
    config: Option<Value>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<McpServerRow> for McpServerRecord {
    fn from(r: McpServerRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            name: r.name,
            transport: r.transport,
            command: r.command,
            args: r.args,
            env: r.env,
            cwd: r.cwd,
            url: r.url,
            enabled: r.enabled,
            config: r.config,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Clone)]
pub struct PgMcpServerStore {
    pool: PgPool,
}

impl PgMcpServerStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl McpServerStore for PgMcpServerStore {
    async fn list(&self, user_id: Uuid) -> Result<Vec<McpServerRecord>, ServerError> {
        let rows = sqlx::query_as::<_, McpServerRow>(
            "SELECT id, user_id, name, transport, command, args, env, cwd, url, enabled, config, created_at, updated_at FROM mcp_servers WHERE user_id = $1 ORDER BY created_at, id",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn get(&self, id: Uuid, user_id: Uuid) -> Result<Option<McpServerRecord>, ServerError> {
        let row = sqlx::query_as::<_, McpServerRow>(
            "SELECT id, user_id, name, transport, command, args, env, cwd, url, enabled, config, created_at, updated_at FROM mcp_servers WHERE id = $1 AND user_id = $2",
        )
        .bind(id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn create(&self, record: McpServerRecord) -> Result<McpServerRecord, ServerError> {
        let row = sqlx::query_as::<_, McpServerRow>(
            "INSERT INTO mcp_servers (id, user_id, name, transport, command, args, env, cwd, url, enabled, config, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13) RETURNING id, user_id, name, transport, command, args, env, cwd, url, enabled, config, created_at, updated_at",
        )
        .bind(record.id)
        .bind(record.user_id)
        .bind(&record.name)
        .bind(&record.transport)
        .bind(&record.command)
        .bind(&record.args)
        .bind(&record.env)
        .bind(&record.cwd)
        .bind(&record.url)
        .bind(record.enabled)
        .bind(&record.config)
        .bind(record.created_at)
        .bind(record.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.into())
    }

    async fn update(
        &self,
        id: Uuid,
        user_id: Uuid,
        patch: McpServerPatch,
    ) -> Result<McpServerRecord, ServerError> {
        let row = sqlx::query_as::<_, McpServerRow>(
            "UPDATE mcp_servers SET name = COALESCE($3, name), transport = COALESCE($4, transport), command = COALESCE($5, command), args = COALESCE($6, args), env = COALESCE($7, env), cwd = COALESCE($8, cwd), url = COALESCE($9, url), enabled = COALESCE($10, enabled), config = COALESCE($11, config), updated_at = now() WHERE id = $1 AND user_id = $2 RETURNING id, user_id, name, transport, command, args, env, cwd, url, enabled, config, created_at, updated_at",
        )
        .bind(id)
        .bind(user_id)
        .bind(&patch.name)
        .bind(&patch.transport)
        .bind(&patch.command)
        .bind(&patch.args)
        .bind(&patch.env)
        .bind(&patch.cwd)
        .bind(&patch.url)
        .bind(patch.enabled)
        .bind(&patch.config)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?
        .ok_or_else(|| ServerError::NotFound("mcp server not found".into()))?;
        Ok(row.into())
    }

    async fn delete(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        let result = sqlx::query("DELETE FROM mcp_servers WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    }
}
