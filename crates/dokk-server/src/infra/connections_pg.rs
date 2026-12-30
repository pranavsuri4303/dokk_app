#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{ConnectionRecord, ConnectionStore};

#[derive(Debug, sqlx::FromRow)]
pub struct ConnectionRow {
    id: Uuid,
    user_id: Uuid,
    kind: String,
    url: String,
    key_hash: Option<String>,
    key_ciphertext: Option<String>,
    key_hint: Option<String>,
    config: Option<serde_json::Value>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<ConnectionRow> for ConnectionRecord {
    fn from(r: ConnectionRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            kind: r.kind,
            url: r.url,
            key_hash: r.key_hash,
            key_ciphertext: r.key_ciphertext,
            key_hint: r.key_hint,
            config: r.config,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Clone)]
pub struct PgConnectionStore {
    pool: PgPool,
}

impl PgConnectionStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ConnectionStore for PgConnectionStore {
    async fn get_connection(&self, id: Uuid) -> Result<Option<ConnectionRecord>, ServerError> {
        let row = sqlx::query_as::<_, ConnectionRow>(
            "SELECT id, user_id, kind, url, key_hash, key_ciphertext, key_hint, config, created_at, updated_at
             FROM connections WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn get_connection_owned(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<ConnectionRecord>, ServerError> {
        let row = sqlx::query_as::<_, ConnectionRow>(
            "SELECT id, user_id, kind, url, key_hash, key_ciphertext, key_hint, config, created_at, updated_at
             FROM connections WHERE id = $1 AND user_id = $2",
        )
        .bind(id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn list_connections(&self, user_id: Uuid) -> Result<Vec<ConnectionRecord>, ServerError> {
        let rows = sqlx::query_as::<_, ConnectionRow>(
            "SELECT id, user_id, kind, url, key_hash, key_ciphertext, key_hint, config, created_at, updated_at
             FROM connections WHERE user_id = $1 ORDER BY created_at, id",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn create_connection(
        &self,
        record: ConnectionRecord,
    ) -> Result<ConnectionRecord, ServerError> {
        let row = sqlx::query_as::<_, ConnectionRow>(
            "INSERT INTO connections (id, user_id, kind, url, key_hash, key_ciphertext, key_hint, config, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
             RETURNING id, user_id, kind, url, key_hash, key_ciphertext, key_hint, config, created_at, updated_at",
        )
        .bind(record.id)
        .bind(record.user_id)
        .bind(&record.kind)
        .bind(&record.url)
        .bind(&record.key_hash)
        .bind(&record.key_ciphertext)
        .bind(&record.key_hint)
        .bind(&record.config)
        .bind(record.created_at)
        .bind(record.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.into())
    }

    async fn update_connection(
        &self,
        record: ConnectionRecord,
    ) -> Result<ConnectionRecord, ServerError> {
        let row = sqlx::query_as::<_, ConnectionRow>(
            "UPDATE connections SET url = $3, key_hash = $4, key_ciphertext = $5, key_hint = $6, config = $7, updated_at = $8
             WHERE id = $1 AND user_id = $2
             RETURNING id, user_id, kind, url, key_hash, key_ciphertext, key_hint, config, created_at, updated_at",
        )
        .bind(record.id)
        .bind(record.user_id)
        .bind(&record.url)
        .bind(&record.key_hash)
        .bind(&record.key_ciphertext)
        .bind(&record.key_hint)
        .bind(&record.config)
        .bind(record.updated_at)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?
        .ok_or_else(|| ServerError::NotFound("connection not found".into()))?;
        Ok(row.into())
    }

    async fn delete_connection(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        let result = sqlx::query("DELETE FROM connections WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    }

    async fn check_connection_unique(
        &self,
        user_id: Uuid,
        kind: &str,
        url: &str,
        exclude_id: Option<Uuid>,
    ) -> Result<bool, ServerError> {
        let count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM connections
             WHERE user_id = $1 AND kind = $2 AND url = $3
               AND ($4::uuid IS NULL OR id != $4)",
        )
        .bind(user_id)
        .bind(kind)
        .bind(url)
        .bind(exclude_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(count == 0)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::assert_is_empty)]
    use super::*;
    use crate::infra::insert_test_user;
    use crate::require_db;

    async fn setup() -> PgPool {
        let url = crate::infra::database_url_for_tests().expect("DOKK_TEST_DATABASE_URL");
        crate::infra::migrated_test_pool(&url).await
    }

    fn rec(uid: Uuid, kind: &str, url: &str) -> ConnectionRecord {
        let now = Utc::now();
        ConnectionRecord {
            id: Uuid::now_v7(),
            user_id: uid,
            kind: kind.into(),
            url: url.into(),
            key_hash: None,
            key_ciphertext: None,
            key_hint: None,
            config: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[tokio::test]
    async fn pg_connection_create_get_list() {
        let _ = require_db!();
        let pool = setup().await;
        let uid = Uuid::now_v7();
        insert_test_user(&pool, uid).await;
        let store = PgConnectionStore::new(pool);

        let mut record = rec(uid, "openai", "https://api.openai.com/v1");
        record.key_hash = Some("deadbeef".into());
        record.key_ciphertext = Some("v1:abc".into());
        record.key_hint = Some("••••1234".into());
        record.config = Some(serde_json::json!({"prefix_id": "oai"}));
        let created = store.create_connection(record).await.unwrap();

        let found = store.get_connection(created.id).await.unwrap().unwrap();
        assert_eq!(found.kind, "openai");
        assert_eq!(found.key_hash.as_deref(), Some("deadbeef"));
        assert_eq!(found.key_ciphertext.as_deref(), Some("v1:abc"));
        assert_eq!(found.key_hint.as_deref(), Some("••••1234"));
        assert_eq!(found.config.unwrap()["prefix_id"], "oai");
        let list = store.list_connections(uid).await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, created.id);
    }

    #[tokio::test]
    async fn pg_connection_update_and_delete() {
        let _ = require_db!();
        let pool = setup().await;
        let uid = Uuid::now_v7();
        insert_test_user(&pool, uid).await;
        let store = PgConnectionStore::new(pool);

        let created = store
            .create_connection(rec(uid, "ollama", "http://localhost:11434"))
            .await
            .unwrap();
        let mut updated = created.clone();
        updated.url = "http://gpu-host:11434".into();
        updated.key_hash = Some("hash".into());
        updated.config = Some(serde_json::json!({"num_ctx": 8192}));
        updated.updated_at = Utc::now();
        let saved = store.update_connection(updated).await.unwrap();
        assert_eq!(saved.url, "http://gpu-host:11434");
        assert_eq!(saved.config.unwrap()["num_ctx"], 8192);

        assert!(store.delete_connection(created.id, uid).await.unwrap());
        assert!(store.get_connection(created.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn pg_connection_ownership() {
        let _ = require_db!();
        let pool = setup().await;
        let u1 = Uuid::now_v7();
        let u2 = Uuid::now_v7();
        insert_test_user(&pool, u1).await;
        insert_test_user(&pool, u2).await;
        let store = PgConnectionStore::new(pool);

        let created = store
            .create_connection(rec(u1, "mcp", "https://mcp.example.com"))
            .await
            .unwrap();
        assert!(store
            .get_connection_owned(created.id, u2)
            .await
            .unwrap()
            .is_none());
        let mut forged = created.clone();
        forged.user_id = u2;
        assert!(store.update_connection(forged).await.is_err());
        assert!(!store.delete_connection(created.id, u2).await.unwrap());
        assert!(store.list_connections(u2).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn pg_connection_uniqueness() {
        let _ = require_db!();
        let pool = setup().await;
        let uid = Uuid::now_v7();
        insert_test_user(&pool, uid).await;
        let store = PgConnectionStore::new(pool);

        let created = store
            .create_connection(rec(uid, "openai", "https://api.openai.com/v1"))
            .await
            .unwrap();
        assert!(!store
            .check_connection_unique(uid, "openai", "https://api.openai.com/v1", None)
            .await
            .unwrap());
        assert!(store
            .check_connection_unique(uid, "openai", "https://api.openai.com/v1", Some(created.id))
            .await
            .unwrap());
        assert!(store
            .check_connection_unique(uid, "ollama", "https://api.openai.com/v1", None)
            .await
            .unwrap());
    }
}
