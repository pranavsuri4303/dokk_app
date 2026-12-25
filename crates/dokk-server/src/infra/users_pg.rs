//! Postgres adapter for [`UserStore`] (signup bootstrap + admin listing).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::users::{AdminUserRecord, UserUpdate};
use crate::store::{UserRecord, UserStore};

fn db(e: &sqlx::Error) -> ServerError {
    ServerError::Database(e.to_string())
}

/// Postgres-backed [`UserStore`].
pub struct PgUserStore {
    pool: PgPool,
}

impl PgUserStore {
    /// Create a new [`PgUserStore`] backed by `pool`.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl UserStore for PgUserStore {
    async fn get_user(&self, id: Uuid) -> Result<Option<UserRecord>, ServerError> {
        let row = sqlx::query_as::<_, UserRow>(
            "SELECT id, email, name, role, profile_image_url FROM users WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn get_user_by_email(&self, email: &str) -> Result<Option<UserRecord>, ServerError> {
        let row = sqlx::query_as::<_, UserRow>(
            "SELECT id, email, name, role, profile_image_url FROM users WHERE email = $1",
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn create_user(&self, record: UserRecord) -> Result<UserRecord, ServerError> {
        sqlx::query(
            "INSERT INTO users (id, email, name, role, profile_image_url)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(record.id)
        .bind(&record.email)
        .bind(&record.name)
        .bind(&record.role)
        .bind(&record.profile_image_url)
        .execute(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(record)
    }

    async fn count_users(&self) -> Result<i64, ServerError> {
        let row: (i64,) = sqlx::query_as("SELECT count(*) FROM users")
            .fetch_one(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.0)
    }

    async fn update_user_role(&self, id: Uuid, role: &str) -> Result<(), ServerError> {
        sqlx::query("UPDATE users SET role = $2 WHERE id = $1")
            .bind(id)
            .bind(role)
            .execute(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(())
    }

    async fn list_users(&self) -> Result<Vec<UserRecord>, ServerError> {
        let rows = sqlx::query_as::<_, UserRow>(
            "SELECT id, email, name, role, profile_image_url FROM users ORDER BY email",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn get_first_user(&self) -> Result<Option<AdminUserRecord>, ServerError> {
        let row = sqlx::query_as::<_, AdminUserRow>(
            "SELECT id, email, name, role, profile_image_url, archived_at
             FROM users ORDER BY id LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db(&e))?;
        Ok(row.map(Into::into))
    }

    async fn get_admin_user(&self, id: Uuid) -> Result<Option<AdminUserRecord>, ServerError> {
        let row = sqlx::query_as::<_, AdminUserRow>(
            "SELECT id, email, name, role, profile_image_url, archived_at
             FROM users WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db(&e))?;
        Ok(row.map(Into::into))
    }

    async fn list_admin_users(&self) -> Result<Vec<AdminUserRecord>, ServerError> {
        let rows = sqlx::query_as::<_, AdminUserRow>(
            "SELECT id, email, name, role, profile_image_url, archived_at
             FROM users ORDER BY email",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db(&e))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn update_user(
        &self,
        id: Uuid,
        update: UserUpdate,
    ) -> Result<Option<AdminUserRecord>, ServerError> {
        let row = sqlx::query_as::<_, AdminUserRow>(
            r"UPDATE users SET
                role = COALESCE($2, role),
                name = COALESCE($3, name),
                email = COALESCE($4, email),
                profile_image_url = COALESCE($5, profile_image_url),
                archived_at = CASE WHEN $6 IS NULL THEN archived_at
                                   WHEN $6 THEN now() ELSE NULL END
              WHERE id = $1
              RETURNING id, email, name, role, profile_image_url, archived_at",
        )
        .bind(id)
        .bind(update.role)
        .bind(update.name)
        .bind(update.email)
        .bind(update.profile_image_url)
        .bind(update.archived)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db(&e))?;
        Ok(row.map(Into::into))
    }

    async fn delete_user(&self, id: Uuid) -> Result<bool, ServerError> {
        let res = sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| db(&e))?;
        Ok(res.rows_affected() > 0)
    }

    async fn get_config(&self, key: &str) -> Result<Option<Value>, ServerError> {
        let row: Option<(Value,)> = sqlx::query_as("SELECT value FROM config WHERE key = $1")
            .bind(key)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| db(&e))?;
        Ok(row.map(|(value,)| value))
    }

    async fn set_config(&self, key: &str, value: &Value) -> Result<(), ServerError> {
        sqlx::query(
            "INSERT INTO config (key, value, updated_at) VALUES ($1, $2, now())
             ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()",
        )
        .bind(key)
        .bind(value)
        .execute(&self.pool)
        .await
        .map_err(|e| db(&e))?;
        Ok(())
    }
}

#[derive(Debug, sqlx::FromRow)]
struct AdminUserRow {
    id: Uuid,
    email: String,
    name: String,
    role: String,
    profile_image_url: Option<String>,
    archived_at: Option<DateTime<Utc>>,
}

impl From<AdminUserRow> for AdminUserRecord {
    fn from(r: AdminUserRow) -> Self {
        Self {
            id: r.id,
            email: r.email,
            name: r.name,
            role: r.role,
            profile_image_url: r.profile_image_url,
            archived_at: r.archived_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
struct UserRow {
    id: Uuid,
    email: String,
    name: String,
    role: String,
    profile_image_url: Option<String>,
}

impl From<UserRow> for UserRecord {
    fn from(r: UserRow) -> Self {
        Self {
            id: r.id,
            email: r.email,
            name: r.name,
            role: r.role,
            profile_image_url: r.profile_image_url,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::postgres::PgPoolOptions;

    async fn test_pool() -> Option<PgPool> {
        let url = crate::infra::database_url_for_tests()?;
        let pool = PgPoolOptions::new()
            .max_connections(2)
            .connect(&url)
            .await
            .expect("connect test db");
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("migrate");
        Some(pool)
    }

    #[tokio::test]
    async fn pg_user_create_count_role_list() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let store = PgUserStore::new(pool.clone());
        let email = format!("pg-{}@test.local", Uuid::now_v7());
        let id = Uuid::now_v7();
        let rec = UserRecord {
            id,
            email: email.clone(),
            name: "PG Test".into(),
            role: "pending".into(),
            profile_image_url: None,
        };
        store.create_user(rec).await.unwrap();
        assert!(store.count_users().await.unwrap() >= 1);
        let found = store.get_user_by_email(&email).await.unwrap().unwrap();
        assert_eq!(found.id, id);
        store.update_user_role(id, "admin").await.unwrap();
        assert_eq!(store.get_user(id).await.unwrap().unwrap().role, "admin");
        let all = store.list_users().await.unwrap();
        assert!(all.iter().any(|u| u.id == id));
        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn pg_user_duplicate_email_rejected() {
        let Some(pool) = test_pool().await else {
            return;
        };
        let store = PgUserStore::new(pool.clone());
        let email = format!("dup-{}@test.local", Uuid::now_v7());
        let rec = UserRecord {
            id: Uuid::now_v7(),
            email: email.clone(),
            name: "Dup".into(),
            role: "pending".into(),
            profile_image_url: None,
        };
        store.create_user(rec.clone()).await.unwrap();
        let mut second = rec;
        second.id = Uuid::now_v7();
        assert!(store.create_user(second).await.is_err());
        sqlx::query("DELETE FROM users WHERE email = $1")
            .bind(&email)
            .execute(&pool)
            .await
            .unwrap();
    }
}
