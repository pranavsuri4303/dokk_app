//! Postgres adapter for `ToolServerStore` (table `tool_servers`, migration 0001).
#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{ToolServerPatch, ToolServerRecord, ToolServerStore};

#[derive(Debug, sqlx::FromRow)]
pub struct ToolServerRow {
    id: Uuid,
    user_id: Uuid,
    name: String,
    url: String,
    config: Option<Value>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<ToolServerRow> for ToolServerRecord {
    fn from(r: ToolServerRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            name: r.name,
            url: r.url,
            config: r.config,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Clone)]
pub struct PgToolServerStore {
    pool: PgPool,
}

impl PgToolServerStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ToolServerStore for PgToolServerStore {
    async fn list_tool_servers(&self, user_id: Uuid) -> Result<Vec<ToolServerRecord>, ServerError> {
        let rows = sqlx::query_as::<_, ToolServerRow>(
            "SELECT id, user_id, name, url, config, created_at, updated_at FROM tool_servers WHERE user_id = $1 ORDER BY created_at, id",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn get_tool_server(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<ToolServerRecord>, ServerError> {
        let row = sqlx::query_as::<_, ToolServerRow>(
            "SELECT id, user_id, name, url, config, created_at, updated_at FROM tool_servers WHERE id = $1 AND user_id = $2",
        )
        .bind(id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn create_tool_server(
        &self,
        record: ToolServerRecord,
    ) -> Result<ToolServerRecord, ServerError> {
        let row = sqlx::query_as::<_, ToolServerRow>(
            "INSERT INTO tool_servers (id, user_id, name, url, config, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id, user_id, name, url, config, created_at, updated_at",
        )
        .bind(record.id)
        .bind(record.user_id)
        .bind(&record.name)
        .bind(&record.url)
        .bind(&record.config)
        .bind(record.created_at)
        .bind(record.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.into())
    }

    async fn update_tool_server(
        &self,
        id: Uuid,
        user_id: Uuid,
        patch: ToolServerPatch,
    ) -> Result<ToolServerRecord, ServerError> {
        let row = sqlx::query_as::<_, ToolServerRow>(
            "UPDATE tool_servers SET name = COALESCE($3, name), url = COALESCE($4, url), config = COALESCE($5, config), updated_at = now() WHERE id = $1 AND user_id = $2 RETURNING id, user_id, name, url, config, created_at, updated_at",
        )
        .bind(id)
        .bind(user_id)
        .bind(&patch.name)
        .bind(&patch.url)
        .bind(&patch.config)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?
        .ok_or_else(|| ServerError::NotFound("tool server not found".into()))?;
        Ok(row.into())
    }

    async fn delete_tool_server(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        let result = sqlx::query("DELETE FROM tool_servers WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::require_db;
    use serde_json::json;

    async fn connect(url: &str) -> PgPool {
        crate::infra::migrated_test_pool(url).await
    }

    fn record(user_id: Uuid) -> ToolServerRecord {
        let now = Utc::now();
        ToolServerRecord {
            id: Uuid::now_v7(),
            user_id,
            name: "Docs MCP".into(),
            url: "https://mcp.example.test/sse".into(),
            config: Some(json!({"type": "mcp", "enable": true})),
            created_at: now,
            updated_at: now,
        }
    }

    #[tokio::test]
    async fn pg_tool_server_crud_roundtrip() {
        let pool = connect(&require_db!()).await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgToolServerStore::new(pool);

        let rec = record(uid);
        let created = store.create_tool_server(rec.clone()).await.unwrap();
        assert_eq!(created.id, rec.id);
        assert_eq!(created.name, "Docs MCP");
        assert_eq!(created.config, Some(json!({"type": "mcp", "enable": true})));

        let found = store.get_tool_server(rec.id, uid).await.unwrap().unwrap();
        assert_eq!(found.url, rec.url);

        let listed = store.list_tool_servers(uid).await.unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, rec.id);

        let updated = store
            .update_tool_server(
                rec.id,
                uid,
                ToolServerPatch {
                    name: Some("Renamed MCP".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(updated.name, "Renamed MCP");
        assert_eq!(updated.url, rec.url);
        assert_eq!(updated.config, rec.config);

        assert!(store.delete_tool_server(rec.id, uid).await.unwrap());
        assert!(store.get_tool_server(rec.id, uid).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn pg_tool_server_missing_returns_none() {
        let pool = connect(&require_db!()).await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgToolServerStore::new(pool);
        let id = Uuid::now_v7();

        assert!(store.get_tool_server(id, uid).await.unwrap().is_none());
        assert!(!store.delete_tool_server(id, uid).await.unwrap());
        assert!(matches!(
            store
                .update_tool_server(id, uid, ToolServerPatch::default())
                .await,
            Err(ServerError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn pg_tool_server_ownership_isolation() {
        let pool = connect(&require_db!()).await;
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, owner).await;
        crate::infra::insert_test_user(&pool, other).await;
        let store = PgToolServerStore::new(pool);

        let rec = record(owner);
        store.create_tool_server(rec.clone()).await.unwrap();

        assert!(store.list_tool_servers(other).await.unwrap().is_empty());
        assert!(store
            .get_tool_server(rec.id, other)
            .await
            .unwrap()
            .is_none());
        assert!(matches!(
            store
                .update_tool_server(
                    rec.id,
                    other,
                    ToolServerPatch {
                        name: Some("Hijacked".into()),
                        ..Default::default()
                    }
                )
                .await,
            Err(ServerError::NotFound(_))
        ));
        assert!(!store.delete_tool_server(rec.id, other).await.unwrap());

        assert_eq!(store.list_tool_servers(owner).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn pg_tool_server_update_url_and_config_only() {
        let pool = connect(&require_db!()).await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgToolServerStore::new(pool);

        let rec = record(uid);
        store.create_tool_server(rec.clone()).await.unwrap();
        let updated = store
            .update_tool_server(
                rec.id,
                uid,
                ToolServerPatch {
                    url: Some("https://mcp.example.test/v2".into()),
                    config: Some(json!({"headers": {"X-Test": "1"}})),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(updated.name, rec.name);
        assert_eq!(updated.url, "https://mcp.example.test/v2");
        assert_eq!(updated.config, Some(json!({"headers": {"X-Test": "1"}})));
        // timestamptz stores microseconds — compare at the DB's precision
        // (Linux Utc::now() carries nanoseconds; macOS does not).
        assert_eq!(
            updated.created_at.timestamp_micros(),
            rec.created_at.timestamp_micros()
        );
        assert!(updated.updated_at >= rec.updated_at);
    }

    #[tokio::test]
    async fn pg_tool_server_null_config_roundtrip() {
        let pool = connect(&require_db!()).await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgToolServerStore::new(pool);

        let mut rec = record(uid);
        rec.config = None;
        let created = store.create_tool_server(rec.clone()).await.unwrap();
        assert_eq!(created.config, None);
        let found = store.get_tool_server(rec.id, uid).await.unwrap().unwrap();
        assert_eq!(found.config, None);
    }
}
