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

    async fn create_file_with_blob(
        &self,
        record: FileRecord,
        blob: &[u8],
    ) -> Result<FileRecord, ServerError> {
        let row = sqlx::query_as::<_, FileRow>(
            "INSERT INTO files (id, user_id, hash, filename, path, content_status, meta, created_at, updated_at, blob) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING id, user_id, hash, filename, path, content_status, meta, created_at, updated_at",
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
        .bind(blob)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(row.into_record())
    }

    async fn get_file_blob(&self, id: Uuid) -> Result<Option<Vec<u8>>, ServerError> {
        let row = sqlx::query_scalar::<_, Option<Vec<u8>>>("SELECT blob FROM files WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| db_err(&e))?;
        Ok(row.flatten())
    }

    async fn set_file_content(
        &self,
        id: Uuid,
        content: Option<&str>,
    ) -> Result<Option<FileRecord>, ServerError> {
        let row = sqlx::query_as::<_, FileRow>(
            "UPDATE files SET meta = CASE WHEN $2::text IS NULL THEN COALESCE(meta, '{}'::jsonb) - 'content' ELSE COALESCE(meta, '{}'::jsonb) || jsonb_build_object('content', $2::text) END, updated_at = now() WHERE id = $1 RETURNING id, user_id, hash, filename, path, content_status, meta, created_at, updated_at",
        )
        .bind(id)
        .bind(content)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(row.map(FileRow::into_record))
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
