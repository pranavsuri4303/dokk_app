#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use super::files_rows::FileRow;
use crate::error::ServerError;
use crate::store::files::{check_transition, glob_to_like_pattern, meta_with_error};
use crate::store::{ContentStatus, FileRecord, FileStore};

fn db_err(e: &sqlx::Error) -> ServerError {
    ServerError::Database(e.to_string())
}

#[derive(Clone)]
pub struct PgFileStore {
    pool: PgPool,
}

impl PgFileStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl FileStore for PgFileStore {
    async fn get_file(&self, id: Uuid) -> Result<Option<FileRecord>, ServerError> {
        let row = sqlx::query_as::<_, FileRow>(
            "SELECT id, user_id, hash, filename, path, content_status, meta, created_at, updated_at FROM files WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(row.map(FileRow::into_record))
    }

    async fn find_file_by_hash(
        &self,
        user_id: Uuid,
        hash: &str,
    ) -> Result<Option<FileRecord>, ServerError> {
        let row = sqlx::query_as::<_, FileRow>(
            "SELECT id, user_id, hash, filename, path, content_status, meta, created_at, updated_at FROM files WHERE user_id = $1 AND hash = $2 ORDER BY updated_at DESC, id DESC LIMIT 1",
        )
        .bind(user_id)
        .bind(hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(row.map(FileRow::into_record))
    }

    async fn list_files(
        &self,
        user_id: Option<Uuid>,
        skip: i64,
        limit: i64,
    ) -> Result<Vec<FileRecord>, ServerError> {
        let rows = sqlx::query_as::<_, FileRow>(
            "SELECT id, user_id, hash, filename, path, content_status, meta, created_at, updated_at FROM files WHERE ($1::uuid IS NULL OR user_id = $1) ORDER BY updated_at DESC, id DESC OFFSET $2 LIMIT $3",
        )
        .bind(user_id)
        .bind(skip)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(rows.into_iter().map(FileRow::into_record).collect())
    }

    async fn count_files(&self, user_id: Option<Uuid>) -> Result<i64, ServerError> {
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM files WHERE ($1::uuid IS NULL OR user_id = $1)",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| db_err(&e))
    }

    async fn search_files(
        &self,
        user_id: Option<Uuid>,
        pattern: &str,
        skip: i64,
        limit: i64,
    ) -> Result<Vec<FileRecord>, ServerError> {
        let rows = sqlx::query_as::<_, FileRow>(
            "SELECT id, user_id, hash, filename, path, content_status, meta, created_at, updated_at FROM files WHERE ($1::uuid IS NULL OR user_id = $1) AND filename ILIKE $2 ESCAPE '\\' ORDER BY created_at DESC, id DESC OFFSET $3 LIMIT $4",
        )
        .bind(user_id)
        .bind(glob_to_like_pattern(pattern))
        .bind(skip)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(rows.into_iter().map(FileRow::into_record).collect())
    }

    async fn create_file(&self, record: FileRecord) -> Result<FileRecord, ServerError> {
        let row = sqlx::query_as::<_, FileRow>(
            "INSERT INTO files (id, user_id, hash, filename, path, content_status, meta, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING id, user_id, hash, filename, path, content_status, meta, created_at, updated_at",
        )
        .bind(record.id)
        .bind(record.user_id)
        .bind(&record.hash)
        .bind(&record.filename)
        .bind(&record.path)
        .bind(record.content_status.as_str())
        .bind(&record.meta)
        .bind(record.created_at)
        .bind(record.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(row.into_record())
    }

    async fn rename_file(
        &self,
        id: Uuid,
        filename: &str,
    ) -> Result<Option<FileRecord>, ServerError> {
        let row = sqlx::query_as::<_, FileRow>(
            "UPDATE files SET filename = $2, meta = (COALESCE(meta, '{}'::jsonb) || jsonb_build_object('name', $2::text)), updated_at = now() WHERE id = $1 RETURNING id, user_id, hash, filename, path, content_status, meta, created_at, updated_at",
        )
        .bind(id)
        .bind(filename)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(row.map(FileRow::into_record))
    }

    async fn update_content_status(
        &self,
        id: Uuid,
        status: ContentStatus,
        error: Option<&str>,
    ) -> Result<Option<FileRecord>, ServerError> {
        // Read-then-write: the transition rule needs the current status. Rows
        // are single-owner and transitions are monotonic, so the race window is
        // harmless (a concurrent update just re-checks the same rule).
        let Some(current) = self.get_file(id).await? else {
            return Ok(None);
        };
        check_transition(current.content_status, status)?;
        let meta = meta_with_error(current.meta.as_ref(), error);
        let row = sqlx::query_as::<_, FileRow>(
            "UPDATE files SET content_status = $2, meta = $3, updated_at = now() WHERE id = $1 RETURNING id, user_id, hash, filename, path, content_status, meta, created_at, updated_at",
        )
        .bind(id)
        .bind(status.as_str())
        .bind(meta)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(row.map(FileRow::into_record))
    }

    async fn delete_file(&self, id: Uuid) -> Result<bool, ServerError> {
        let result = sqlx::query("DELETE FROM files WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| db_err(&e))?;
        Ok(result.rows_affected() > 0)
    }

    async fn delete_all_files(&self) -> Result<bool, ServerError> {
        sqlx::query("DELETE FROM files")
            .execute(&self.pool)
            .await
            .map_err(|e| db_err(&e))?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::ContentStatus;
    use chrono::{DateTime, Utc};

    async fn setup(url: &str) -> PgPool {
        let pool = PgPool::connect(url).await.expect("connect test db");
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .expect("migrate");
        pool
    }

    fn rec(user: Uuid, name: &str, hash: Option<&str>, ts: DateTime<Utc>) -> FileRecord {
        FileRecord {
            id: Uuid::now_v7(),
            user_id: user,
            hash: hash.map(str::to_string),
            filename: name.to_string(),
            path: None,
            content_status: ContentStatus::Pending,
            meta: Some(serde_json::json!({"name": name})),
            created_at: ts,
            updated_at: ts,
        }
    }

    #[tokio::test]
    async fn pg_file_create_get_and_hash_dedup() {
        let url = crate::require_db!();
        let pool = setup(&url).await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgFileStore::new(pool);

        let now = Utc::now();
        let created = store
            .create_file(rec(uid, "a.txt", Some("h1"), now))
            .await
            .unwrap();
        assert_eq!(created.content_status, ContentStatus::Pending);
        let found = store.get_file(created.id).await.unwrap().unwrap();
        assert_eq!(found.filename, "a.txt");
        assert_eq!(found.hash.as_deref(), Some("h1"));

        let hit = store.find_file_by_hash(uid, "h1").await.unwrap().unwrap();
        assert_eq!(hit.id, created.id);
        // Another user never matches; an unknown hash is None.
        assert!(store
            .find_file_by_hash(Uuid::now_v7(), "h1")
            .await
            .unwrap()
            .is_none());
        assert!(store
            .find_file_by_hash(uid, "nope")
            .await
            .unwrap()
            .is_none());
        assert!(store.get_file(Uuid::now_v7()).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn pg_file_list_search_and_count() {
        let url = crate::require_db!();
        let pool = setup(&url).await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgFileStore::new(pool);

        let base = Utc::now();
        for (i, name) in ["alpha.txt", "beta.TXT", "gamma.md"].iter().enumerate() {
            let ts = base + chrono::Duration::seconds(i64::try_from(i).unwrap());
            store.create_file(rec(uid, name, None, ts)).await.unwrap();
        }
        let listed = store.list_files(Some(uid), 0, 50).await.unwrap();
        assert_eq!(listed.len(), 3);
        assert_eq!(listed[0].filename, "gamma.md");
        let paged = store.list_files(Some(uid), 1, 1).await.unwrap();
        assert_eq!(paged.len(), 1);
        assert_eq!(store.count_files(Some(uid)).await.unwrap(), 3);

        let hits = store
            .search_files(Some(uid), "*.txt", 0, 100)
            .await
            .unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].filename, "beta.TXT");
        assert!(store
            .search_files(Some(uid), "*.pdf", 0, 100)
            .await
            .unwrap()
            .is_empty());
        assert_eq!(
            store
                .search_files(Some(uid), "*", 0, 2)
                .await
                .unwrap()
                .len(),
            2
        );
    }

    #[tokio::test]
    async fn pg_file_rename_and_status_machine() {
        let url = crate::require_db!();
        let pool = setup(&url).await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgFileStore::new(pool);

        let created = store
            .create_file(rec(uid, "a.txt", None, Utc::now()))
            .await
            .unwrap();
        let renamed = store
            .rename_file(created.id, "b.txt")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(renamed.filename, "b.txt");
        assert_eq!(renamed.meta.unwrap()["name"], "b.txt");
        assert!(store
            .rename_file(Uuid::now_v7(), "x")
            .await
            .unwrap()
            .is_none());

        // pending -> processing -> error (stores meta.error) -> retry clears -> ready
        let p = store
            .update_content_status(created.id, ContentStatus::Processing, None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(p.content_status, ContentStatus::Processing);
        let e = store
            .update_content_status(created.id, ContentStatus::Error, Some("boom"))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(e.content_status, ContentStatus::Error);
        assert_eq!(e.meta.as_ref().unwrap()["error"], "boom");
        let retry = store
            .update_content_status(created.id, ContentStatus::Processing, None)
            .await
            .unwrap()
            .unwrap();
        assert!(retry.meta.as_ref().unwrap().get("error").is_none());
        assert_eq!(retry.meta.as_ref().unwrap()["name"], "b.txt");
        let ready = store
            .update_content_status(created.id, ContentStatus::Ready, None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(ready.content_status, ContentStatus::Ready);
        // ready is terminal
        assert!(store
            .update_content_status(created.id, ContentStatus::Processing, None)
            .await
            .is_err());
        assert!(store
            .update_content_status(Uuid::now_v7(), ContentStatus::Processing, None)
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn pg_file_delete() {
        let url = crate::require_db!();
        let pool = setup(&url).await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgFileStore::new(pool);

        let created = store
            .create_file(rec(uid, "a.txt", None, Utc::now()))
            .await
            .unwrap();
        assert!(store.delete_file(created.id).await.unwrap());
        assert!(store.get_file(created.id).await.unwrap().is_none());
        assert!(!store.delete_file(created.id).await.unwrap());
        // delete_all_files is not exercised here: it empties the shared table
        // while sibling PG tests run in parallel (mock store covers it).
    }
}
