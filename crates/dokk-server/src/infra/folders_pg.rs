#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{FolderRecord, FolderStore};

#[derive(Debug, sqlx::FromRow)]
pub struct FolderRow {
    id: Uuid,
    user_id: Uuid,
    parent_id: Option<Uuid>,
    name: String,
    is_expanded: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<FolderRow> for FolderRecord {
    fn from(r: FolderRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            parent_id: r.parent_id,
            name: r.name,
            is_expanded: r.is_expanded,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Clone)]
pub struct PgFolderStore {
    pool: PgPool,
}

impl PgFolderStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl FolderStore for PgFolderStore {
    async fn get_folder(&self, id: Uuid) -> Result<Option<FolderRecord>, ServerError> {
        let row = sqlx::query_as::<_, FolderRow>(
            "SELECT id, user_id, parent_id, name, is_expanded, created_at, updated_at FROM folders WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn get_folder_owned(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<FolderRecord>, ServerError> {
        let row = sqlx::query_as::<_, FolderRow>(
            "SELECT id, user_id, parent_id, name, is_expanded, created_at, updated_at FROM folders WHERE id = $1 AND user_id = $2",
        )
        .bind(id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn list_folders(&self, user_id: Uuid) -> Result<Vec<FolderRecord>, ServerError> {
        let rows = sqlx::query_as::<_, FolderRow>(
            "SELECT id, user_id, parent_id, name, is_expanded, created_at, updated_at FROM folders WHERE user_id = $1 ORDER BY created_at",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn create_folder(&self, record: FolderRecord) -> Result<FolderRecord, ServerError> {
        let row = sqlx::query_as::<_, FolderRow>(
            "INSERT INTO folders (id, user_id, parent_id, name, is_expanded, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id, user_id, parent_id, name, is_expanded, created_at, updated_at",
        )
        .bind(record.id)
        .bind(record.user_id)
        .bind(record.parent_id)
        .bind(&record.name)
        .bind(record.is_expanded)
        .bind(record.created_at)
        .bind(record.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.into())
    }

    async fn update_folder(
        &self,
        id: Uuid,
        user_id: Uuid,
        name: Option<String>,
    ) -> Result<FolderRecord, ServerError> {
        let row = sqlx::query_as::<_, FolderRow>(
            "UPDATE folders SET name = COALESCE($3, name), updated_at = now() WHERE id = $1 AND user_id = $2 RETURNING id, user_id, parent_id, name, is_expanded, created_at, updated_at",
        )
        .bind(id)
        .bind(user_id)
        .bind(name)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?
        .ok_or_else(|| ServerError::NotFound("folder not found".into()))?;
        Ok(row.into())
    }

    async fn update_folder_parent(
        &self,
        id: Uuid,
        user_id: Uuid,
        parent_id: Option<Uuid>,
    ) -> Result<FolderRecord, ServerError> {
        let row = sqlx::query_as::<_, FolderRow>(
            "UPDATE folders SET parent_id = $3, updated_at = now() WHERE id = $1 AND user_id = $2 RETURNING id, user_id, parent_id, name, is_expanded, created_at, updated_at",
        )
        .bind(id)
        .bind(user_id)
        .bind(parent_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?
        .ok_or_else(|| ServerError::NotFound("folder not found".into()))?;
        Ok(row.into())
    }

    async fn update_folder_expanded(
        &self,
        id: Uuid,
        user_id: Uuid,
        is_expanded: bool,
    ) -> Result<FolderRecord, ServerError> {
        let row = sqlx::query_as::<_, FolderRow>(
            "UPDATE folders SET is_expanded = $3, updated_at = now() WHERE id = $1 AND user_id = $2 RETURNING id, user_id, parent_id, name, is_expanded, created_at, updated_at",
        )
        .bind(id)
        .bind(user_id)
        .bind(is_expanded)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?
        .ok_or_else(|| ServerError::NotFound("folder not found".into()))?;
        Ok(row.into())
    }

    async fn delete_folder(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        let result = sqlx::query("DELETE FROM folders WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    }

    async fn check_name_unique(
        &self,
        user_id: Uuid,
        parent_id: Option<Uuid>,
        name: &str,
        exclude_id: Option<Uuid>,
    ) -> Result<bool, ServerError> {
        let name_lower = name.to_lowercase();
        let row = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM folders WHERE user_id = $1 AND parent_id IS NOT DISTINCT FROM $2 AND LOWER(name) = $3 AND ($4::uuid IS NULL OR id != $4)",
        )
        .bind(user_id)
        .bind(parent_id)
        .bind(&name_lower)
        .bind(exclude_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row == 0)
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
    async fn pg_folder_create_and_get() {
        let url = database_url_for_tests();
        if url.is_none() {
            return;
        }
        let pool = setup().await;
        let uid = Uuid::now_v7();
        let fid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgFolderStore::new(pool);
        let created = store
            .create_folder(FolderRecord {
                id: fid,
                user_id: uid,
                parent_id: None,
                name: "Test".into(),
                is_expanded: true,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .await
            .unwrap();
        assert_eq!(created.name, "Test");

        let found = store.get_folder(fid).await.unwrap().unwrap();
        assert_eq!(found.name, "Test");
    }

    #[tokio::test]
    async fn pg_folder_list_and_delete() {
        let url = database_url_for_tests();
        if url.is_none() {
            return;
        }
        let pool = setup().await;
        let uid = Uuid::now_v7();
        let f1 = Uuid::now_v7();
        let f2 = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgFolderStore::new(pool);
        store
            .create_folder(FolderRecord {
                id: f1,
                user_id: uid,
                parent_id: None,
                name: "A".into(),
                is_expanded: true,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .await
            .unwrap();
        store
            .create_folder(FolderRecord {
                id: f2,
                user_id: uid,
                parent_id: Some(f1),
                name: "B".into(),
                is_expanded: false,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .await
            .unwrap();

        let list = store.list_folders(uid).await.unwrap();
        assert_eq!(list.len(), 2);

        store.delete_folder(f2, uid).await.unwrap();
        assert!(store.get_folder(f2).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn pg_folder_ownership() {
        let url = database_url_for_tests();
        if url.is_none() {
            return;
        }
        let pool = setup().await;
        let u1 = Uuid::now_v7();
        let u2 = Uuid::now_v7();
        let fid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, u1).await;
        crate::infra::insert_test_user(&pool, u2).await;
        let store = PgFolderStore::new(pool);
        store
            .create_folder(FolderRecord {
                id: fid,
                user_id: u1,
                parent_id: None,
                name: "Mine".into(),
                is_expanded: true,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .await
            .unwrap();

        assert!(store.get_folder_owned(fid, u2).await.unwrap().is_none());
        assert!(!store.delete_folder(fid, u2).await.unwrap());
    }

    #[tokio::test]
    async fn pg_folder_name_unique() {
        let url = database_url_for_tests();
        if url.is_none() {
            return;
        }
        let pool = setup().await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgFolderStore::new(pool);
        store
            .create_folder(FolderRecord {
                id: Uuid::now_v7(),
                user_id: uid,
                parent_id: None,
                name: "Work".into(),
                is_expanded: true,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .await
            .unwrap();
        assert!(!store
            .check_name_unique(uid, None, "work", None)
            .await
            .unwrap());
        assert!(store
            .check_name_unique(uid, None, "Personal", None)
            .await
            .unwrap());
    }
}
