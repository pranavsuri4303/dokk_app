#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{PinRecord, PinStore};

#[derive(Debug, sqlx::FromRow)]
pub struct PinRow {
    id: Uuid,
    user_id: Uuid,
    resource_type: String,
    resource_id: Uuid,
    ordinal: i32,
    pinned_at: DateTime<Utc>,
}

impl From<PinRow> for PinRecord {
    fn from(r: PinRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            resource_type: r.resource_type,
            resource_id: r.resource_id,
            ordinal: r.ordinal,
            pinned_at: r.pinned_at,
        }
    }
}

#[derive(Clone)]
pub struct PgPinStore {
    pool: PgPool,
}

impl PgPinStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl PinStore for PgPinStore {
    async fn list_pins(
        &self,
        user_id: Uuid,
        resource_type: Option<&str>,
    ) -> Result<Vec<PinRecord>, ServerError> {
        let rows: Vec<PinRow> = if let Some(rt) = resource_type {
            sqlx::query_as(
                "SELECT id, user_id, resource_type, resource_id, ordinal, pinned_at FROM resource_pins WHERE user_id = $1 AND resource_type = $2 ORDER BY pinned_at",
            )
            .bind(user_id)
            .bind(rt)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?
        } else {
            sqlx::query_as(
                "SELECT id, user_id, resource_type, resource_id, ordinal, pinned_at FROM resource_pins WHERE user_id = $1 ORDER BY pinned_at",
            )
            .bind(user_id)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?
        };
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn create_pin(
        &self,
        user_id: Uuid,
        resource_type: &str,
        resource_id: Uuid,
    ) -> Result<PinRecord, ServerError> {
        sqlx::query(
            "INSERT INTO resource_pins (user_id, resource_type, resource_id, ordinal, pinned_at) VALUES ($1, $2, $3, 0, now()) ON CONFLICT (user_id, resource_type, resource_id) DO NOTHING",
        )
        .bind(user_id)
        .bind(resource_type)
        .bind(resource_id)
        .execute(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        let row = sqlx::query_as::<_, PinRow>(
            "SELECT id, user_id, resource_type, resource_id, ordinal, pinned_at FROM resource_pins WHERE user_id = $1 AND resource_type = $2 AND resource_id = $3",
        )
        .bind(user_id)
        .bind(resource_type)
        .bind(resource_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?
        .ok_or_else(|| ServerError::Internal("pin insert failed".into()))?;
        Ok(row.into())
    }

    async fn delete_pin(
        &self,
        user_id: Uuid,
        resource_type: &str,
        resource_id: Uuid,
    ) -> Result<bool, ServerError> {
        let result = sqlx::query(
            "DELETE FROM resource_pins WHERE user_id = $1 AND resource_type = $2 AND resource_id = $3",
        )
        .bind(user_id)
        .bind(resource_type)
        .bind(resource_id)
        .execute(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::database_url_for_tests;
    use sqlx::PgPool;

    async fn setup() -> PgPool {
        let url = database_url_for_tests().expect("DOKK_TEST_DATABASE_URL not set");
        crate::infra::migrated_test_pool(&url).await
    }

    #[tokio::test]
    async fn pg_pin_create_list_delete() {
        let url = database_url_for_tests();
        if url.is_none() {
            return;
        }
        let pool = setup().await;
        let uid = Uuid::now_v7();
        let rid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgPinStore::new(pool);

        let created = store.create_pin(uid, "folder", rid).await.unwrap();
        assert_eq!(created.resource_type, "folder");

        let list = store.list_pins(uid, None).await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].resource_id, rid);

        let deleted = store.delete_pin(uid, "folder", rid).await.unwrap();
        assert!(deleted);

        let list = store.list_pins(uid, None).await.unwrap();
        assert_eq!(list.as_slice(), []);
    }

    #[tokio::test]
    async fn pg_pin_cross_user_ownership() {
        let url = database_url_for_tests();
        if url.is_none() {
            return;
        }
        let pool = setup().await;
        let u1 = Uuid::now_v7();
        let u2 = Uuid::now_v7();
        let rid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, u1).await;
        crate::infra::insert_test_user(&pool, u2).await;
        let store = PgPinStore::new(pool);

        store.create_pin(u1, "folder", rid).await.unwrap();
        assert_eq!(store.list_pins(u2, None).await.unwrap().as_slice(), []);
        assert!(!store.delete_pin(u2, "folder", rid).await.unwrap());
    }

    #[tokio::test]
    async fn pg_pin_timestamp_is_datetime_not_ns() {
        let url = database_url_for_tests();
        if url.is_none() {
            return;
        }
        let pool = setup().await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgPinStore::new(pool);
        let created = store
            .create_pin(uid, "folder", Uuid::now_v7())
            .await
            .unwrap();
        let now = Utc::now();
        let diff = now.signed_duration_since(created.pinned_at);
        assert!(diff.num_seconds().unsigned_abs() < 5);
    }

    #[tokio::test]
    async fn pg_pin_filter_by_resource_type() {
        let url = database_url_for_tests();
        if url.is_none() {
            return;
        }
        let pool = setup().await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgPinStore::new(pool);

        store
            .create_pin(uid, "folder", Uuid::now_v7())
            .await
            .unwrap();
        store.create_pin(uid, "note", Uuid::now_v7()).await.unwrap();

        let folders = store.list_pins(uid, Some("folder")).await.unwrap();
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].resource_type, "folder");
    }

    #[tokio::test]
    async fn pg_pin_idempotent_create() {
        let url = database_url_for_tests();
        if url.is_none() {
            return;
        }
        let pool = setup().await;
        let uid = Uuid::now_v7();
        let rid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgPinStore::new(pool);

        let first = store.create_pin(uid, "folder", rid).await.unwrap();
        let second = store.create_pin(uid, "folder", rid).await.unwrap();
        assert_eq!(first.id, second.id);
        assert_eq!(first.pinned_at, second.pinned_at);
    }
}
