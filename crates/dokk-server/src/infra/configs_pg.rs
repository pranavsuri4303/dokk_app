#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;

use crate::error::ServerError;
use crate::store::configs::SIGNUP_ENABLED_KEY;
use crate::store::{ConfigRecord, ConfigStore};

#[derive(Debug, sqlx::FromRow)]
pub struct ConfigRow {
    key: String,
    value: Value,
    updated_at: Option<DateTime<Utc>>,
}

impl From<ConfigRow> for ConfigRecord {
    fn from(r: ConfigRow) -> Self {
        Self {
            key: r.key,
            value: r.value,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Clone)]
pub struct PgConfigStore {
    pool: PgPool,
}

impl PgConfigStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn db_err(e: &sqlx::Error) -> ServerError {
    ServerError::Database(e.to_string())
}

#[async_trait]
impl ConfigStore for PgConfigStore {
    async fn get(&self, key: &str) -> Result<Option<ConfigRecord>, ServerError> {
        let row = sqlx::query_as::<_, ConfigRow>(
            "SELECT key, value, updated_at FROM config WHERE key = $1",
        )
        .bind(key)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(row.map(Into::into))
    }

    async fn get_many(&self, keys: &[&str]) -> Result<Vec<ConfigRecord>, ServerError> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let keys: Vec<String> = keys.iter().map(|k| (*k).to_string()).collect();
        let rows = sqlx::query_as::<_, ConfigRow>(
            "SELECT key, value, updated_at FROM config WHERE key = ANY($1::text[]) ORDER BY key",
        )
        .bind(&keys)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn get_all(&self) -> Result<Vec<ConfigRecord>, ServerError> {
        let rows = sqlx::query_as::<_, ConfigRow>(
            "SELECT key, value, updated_at FROM config ORDER BY key",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn get_namespace(&self, namespace: &str) -> Result<Vec<ConfigRecord>, ServerError> {
        // Escape LIKE metacharacters so a namespace is always a literal prefix (P6).
        let escaped = namespace
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        let pattern = format!("{escaped}.%");
        let rows = sqlx::query_as::<_, ConfigRow>(
            "SELECT key, value, updated_at FROM config WHERE key LIKE $1 ESCAPE '\\' ORDER BY key",
        )
        .bind(pattern)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn upsert(&self, entries: Vec<(String, Value)>) -> Result<(), ServerError> {
        let mut tx = self.pool.begin().await.map_err(|e| db_err(&e))?;
        for (key, value) in entries {
            sqlx::query(
                "INSERT INTO config (key, value, updated_at) VALUES ($1, $2, now()) \
                 ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()",
            )
            .bind(&key)
            .bind(&value)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(&e))?;
        }
        tx.commit().await.map_err(|e| db_err(&e))?;
        Ok(())
    }

    async fn get_signup_enabled(&self) -> Result<Option<bool>, ServerError> {
        Ok(self
            .get(SIGNUP_ENABLED_KEY)
            .await?
            .and_then(|r| r.value.as_bool()))
    }

    async fn set_signup_enabled(&self, enabled: bool) -> Result<(), ServerError> {
        self.upsert(vec![(SIGNUP_ENABLED_KEY.to_string(), Value::Bool(enabled))])
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::require_db;
    use serde_json::json;

    async fn setup() -> PgPool {
        let url = crate::infra::database_url_for_tests().expect("DOKK_TEST_DATABASE_URL not set");
        crate::infra::migrated_test_pool(&url).await
    }

    async fn cleanup(pool: &PgPool, pattern: &str) {
        sqlx::query("DELETE FROM config WHERE key LIKE $1")
            .bind(pattern)
            .execute(pool)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn pg_config_upsert_get_roundtrip() {
        let _ = require_db!();
        let pool = setup().await;
        let ns = format!("pgtest-{}", uuid::Uuid::now_v7());
        let store = PgConfigStore::new(pool.clone());
        let a = format!("{ns}.a");
        let b = format!("{ns}.b");

        store
            .upsert(vec![
                (a.clone(), json!({"n": 1})),
                (b.clone(), json!([1, 2])),
            ])
            .await
            .unwrap();
        assert_eq!(store.get(&a).await.unwrap().unwrap().value, json!({"n": 1}));
        assert!(store.get(&a).await.unwrap().unwrap().updated_at.is_some());

        store
            .upsert(vec![(a.clone(), json!("replaced"))])
            .await
            .unwrap();
        assert_eq!(
            store.get(&a).await.unwrap().unwrap().value,
            json!("replaced")
        );

        let all = store.get_all().await.unwrap();
        assert!(all.iter().any(|r| r.key == b));
        let many = store.get_many(&[a.as_str(), "missing.key"]).await.unwrap();
        assert_eq!(many.len(), 1);
        assert_eq!(many[0].key, a);

        cleanup(&pool, &format!("{ns}.%")).await;
        assert!(store.get(&a).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn pg_config_namespace_escapes_wildcards() {
        let _ = require_db!();
        let pool = setup().await;
        let id = uuid::Uuid::now_v7();
        // a_b and aXb collide only if `_` is treated as a LIKE wildcard.
        let literal = format!("pgtest_{id}.k");
        let decoy = format!("pgtestX{id}.k");
        let store = PgConfigStore::new(pool.clone());
        store
            .upsert(vec![(literal.clone(), json!(1)), (decoy.clone(), json!(2))])
            .await
            .unwrap();

        let rows = store.get_namespace(&format!("pgtest_{id}")).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].key, literal);

        cleanup(&pool, &format!("pgtest%{id}.k")).await;
    }

    #[tokio::test]
    async fn pg_config_signup_flag_roundtrip() {
        let _ = require_db!();
        let pool = setup().await;
        let store = PgConfigStore::new(pool);
        store.set_signup_enabled(false).await.unwrap();
        assert_eq!(store.get_signup_enabled().await.unwrap(), Some(false));
        store.set_signup_enabled(true).await.unwrap();
        assert_eq!(store.get_signup_enabled().await.unwrap(), Some(true));
    }
}
