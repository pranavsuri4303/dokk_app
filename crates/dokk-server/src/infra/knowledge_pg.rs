#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::Utc;
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

use crate::error::ServerError;
use crate::infra::knowledge_rows::{
    bind_all, delete_directory, directory_conflict, search_knowledge, visibility_sql, DirectoryRow,
    KnowledgeRow, LinkRow, DIRECTORY_COLS, KNOWLEDGE_COLS, LINK_COLS,
};
use crate::store::knowledge::{
    DirectoryDeleteOutcome, KnowledgeDirectoryRecord, KnowledgeFileLink, KnowledgeListItem,
    KnowledgeListQuery, KnowledgePermission, KnowledgeRecord, KnowledgeScope, KnowledgeStore,
};

#[allow(clippy::needless_pass_by_value)]
fn db_err(e: sqlx::Error) -> ServerError {
    ServerError::Database(e.to_string())
}

macro_rules! qa {
    ($ty:ty, $sql:expr $(, $v:expr)* $(,)?) => {{
        let mut query = sqlx::query_as::<_, $ty>(AssertSqlSafe($sql));
        $(query = query.bind($v);)*
        query
    }};
}

#[derive(Clone)]
pub struct PgKnowledgeStore {
    pool: PgPool,
}

impl PgKnowledgeStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct OwnerRow {
    user_id: Uuid,
}

const K_RETURNING: &str ="RETURNING id, user_id, name, COALESCE(description, '') AS description, meta, created_at, updated_at";
const D_RETURNING: &str =
    "RETURNING id, knowledge_id, parent_id, name, user_id, created_at, updated_at";
const L_RETURNING: &str =
    "RETURNING id, knowledge_id, file_id, directory_id, user_id, created_at, updated_at";

#[async_trait]
impl KnowledgeStore for PgKnowledgeStore {
    async fn get_knowledge(&self, id: Uuid) -> Result<Option<KnowledgeRecord>, ServerError> {
        let sql = format!("SELECT {KNOWLEDGE_COLS} FROM knowledge k WHERE k.id = $1");
        let row = qa!(KnowledgeRow, sql, id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(row.map(Into::into))
    }

    async fn create_knowledge(
        &self,
        record: KnowledgeRecord,
    ) -> Result<KnowledgeRecord, ServerError> {
        let sql = format!(
            "INSERT INTO knowledge (id, user_id, name, description, meta, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7) {K_RETURNING}"
        );
        let row = qa!(
            KnowledgeRow,
            sql,
            record.id,
            record.user_id,
            record.name,
            record.description,
            record.meta,
            record.created_at,
            record.updated_at
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.into())
    }

    async fn update_knowledge(
        &self,
        id: Uuid,
        name: &str,
        description: &str,
        meta: Option<serde_json::Value>,
    ) -> Result<Option<KnowledgeRecord>, ServerError> {
        let sql = format!(
            "UPDATE knowledge SET name = $2, description = $3, meta = COALESCE($4::jsonb, meta), updated_at = now() WHERE id = $1 {K_RETURNING}"
        );
        let row = qa!(KnowledgeRow, sql, id, name, description, meta)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(row.map(Into::into))
    }

    async fn touch_knowledge(&self, id: Uuid) -> Result<(), ServerError> {
        sqlx::query("UPDATE knowledge SET updated_at = now() WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    async fn delete_knowledge(&self, id: Uuid) -> Result<bool, ServerError> {
        let res = sqlx::query("DELETE FROM knowledge WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(res.rows_affected() > 0)
    }

    async fn search_knowledge(
        &self,
        query: KnowledgeListQuery,
    ) -> Result<(Vec<KnowledgeListItem>, i64), ServerError> {
        search_knowledge(&self.pool, query).await
    }

    async fn list_owner_ids(&self, scope: &KnowledgeScope) -> Result<Vec<Uuid>, ServerError> {
        let mut binds = Vec::new();
        let visibility = visibility_sql(&mut binds, scope, KnowledgePermission::Read);
        let sql = format!("SELECT DISTINCT k.user_id FROM knowledge k WHERE {visibility}");
        let rows = bind_all(sqlx::query_as::<_, OwnerRow>(AssertSqlSafe(sql)), &binds)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(rows.into_iter().map(|r| r.user_id).collect())
    }

    async fn count_files(&self, knowledge_id: Uuid) -> Result<i64, ServerError> {
        sqlx::query_scalar("SELECT COUNT(*) FROM knowledge_files WHERE knowledge_id = $1")
            .bind(knowledge_id)
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)
    }

    async fn add_file_link(
        &self,
        link: KnowledgeFileLink,
    ) -> Result<Option<KnowledgeFileLink>, ServerError> {
        if self
            .get_file_link(link.knowledge_id, link.file_id)
            .await?
            .is_some()
        {
            return Ok(None);
        }
        let sql = format!(
            "INSERT INTO knowledge_files (id, knowledge_id, file_id, directory_id, user_id, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING {L_RETURNING}"
        );
        let row = qa!(
            LinkRow,
            sql,
            link.id,
            link.knowledge_id,
            link.file_id,
            link.directory_id,
            link.user_id,
            link.created_at,
            link.updated_at
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.map(Into::into))
    }

    async fn get_file_link(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
    ) -> Result<Option<KnowledgeFileLink>, ServerError> {
        let sql = format!(
            "SELECT {LINK_COLS} FROM knowledge_files WHERE knowledge_id = $1 AND file_id = $2 LIMIT 1"
        );
        let row = qa!(LinkRow, sql, knowledge_id, file_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(row.map(Into::into))
    }

    async fn remove_file_link(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
    ) -> Result<bool, ServerError> {
        let res =
            sqlx::query("DELETE FROM knowledge_files WHERE knowledge_id = $1 AND file_id = $2")
                .bind(knowledge_id)
                .bind(file_id)
                .execute(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(res.rows_affected() > 0)
    }

    async fn list_file_links(
        &self,
        knowledge_id: Uuid,
    ) -> Result<Vec<KnowledgeFileLink>, ServerError> {
        let sql = format!(
            "SELECT {LINK_COLS} FROM knowledge_files WHERE knowledge_id = $1 ORDER BY created_at, id"
        );
        let rows = qa!(LinkRow, sql, knowledge_id)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn list_file_links_for(
        &self,
        knowledge_ids: &[Uuid],
    ) -> Result<Vec<KnowledgeFileLink>, ServerError> {
        if knowledge_ids.is_empty() {
            return Ok(Vec::new());
        }
        let sql = format!(
            "SELECT {LINK_COLS} FROM knowledge_files WHERE knowledge_id = ANY($1) ORDER BY created_at, id"
        );
        let rows = qa!(LinkRow, sql, knowledge_ids.to_vec())
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn remove_all_file_links(&self, knowledge_id: Uuid) -> Result<u64, ServerError> {
        let res = sqlx::query("DELETE FROM knowledge_files WHERE knowledge_id = $1")
            .bind(knowledge_id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(res.rows_affected())
    }

    async fn set_file_directory(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
        directory_id: Option<Uuid>,
    ) -> Result<bool, ServerError> {
        let res = sqlx::query(
            "UPDATE knowledge_files SET directory_id = $3, updated_at = now() WHERE knowledge_id = $1 AND file_id = $2",
        )
        .bind(knowledge_id)
        .bind(file_id)
        .bind(directory_id)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(res.rows_affected() > 0)
    }

    async fn get_directory(
        &self,
        id: Uuid,
    ) -> Result<Option<KnowledgeDirectoryRecord>, ServerError> {
        let sql = format!("SELECT {DIRECTORY_COLS} FROM knowledge_directories WHERE id = $1");
        let row = qa!(DirectoryRow, sql, id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(row.map(Into::into))
    }

    async fn create_directory(
        &self,
        record: KnowledgeDirectoryRecord,
    ) -> Result<Option<KnowledgeDirectoryRecord>, ServerError> {
        let exists: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM knowledge_directories WHERE knowledge_id = $1 AND parent_id IS NOT DISTINCT FROM $2 AND name = $3 LIMIT 1",
        )
        .bind(record.knowledge_id)
        .bind(record.parent_id)
        .bind(&record.name)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        if exists.is_some() {
            return Ok(None);
        }
        let sql = format!(
            "INSERT INTO knowledge_directories (id, knowledge_id, parent_id, name, user_id, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING {D_RETURNING}"
        );
        let row = qa!(
            DirectoryRow,
            sql,
            record.id,
            record.knowledge_id,
            record.parent_id,
            record.name,
            record.user_id,
            record.created_at,
            record.updated_at
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.map(Into::into))
    }

    async fn list_directories(
        &self,
        knowledge_id: Uuid,
    ) -> Result<Vec<KnowledgeDirectoryRecord>, ServerError> {
        let sql = format!(
            "SELECT {DIRECTORY_COLS} FROM knowledge_directories WHERE knowledge_id = $1 ORDER BY name ASC, id ASC"
        );
        let rows = qa!(DirectoryRow, sql, knowledge_id)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn update_directory(
        &self,
        id: Uuid,
        name: Option<&str>,
        parent_id: Option<Option<Uuid>>,
    ) -> Result<Option<KnowledgeDirectoryRecord>, ServerError> {
        let Some(current) = self.get_directory(id).await? else {
            return Ok(None);
        };
        let new_parent = parent_id.unwrap_or(current.parent_id);
        let new_name = name.map_or(current.name.clone(), str::to_string);
        if directory_conflict(&self.pool, current.knowledge_id, id, new_parent, &new_name).await? {
            return Ok(None);
        }
        let sql = format!(
            "UPDATE knowledge_directories SET name = $2, parent_id = $3, updated_at = $4 WHERE id = $1 {D_RETURNING}"
        );
        let row = qa!(DirectoryRow, sql, id, new_name, new_parent, Utc::now())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(row.map(Into::into))
    }

    async fn delete_directory(
        &self,
        knowledge_id: Uuid,
        dir_id: Uuid,
        move_files: bool,
    ) -> Result<DirectoryDeleteOutcome, ServerError> {
        let Some(root) = self.get_directory(dir_id).await? else {
            return Ok(DirectoryDeleteOutcome::default());
        };
        if root.knowledge_id != knowledge_id {
            return Ok(DirectoryDeleteOutcome::default());
        }
        let file_ids =
            delete_directory(&self.pool, knowledge_id, root.parent_id, dir_id, move_files).await?;
        Ok(DirectoryDeleteOutcome {
            deleted: true,
            file_ids,
        })
    }

    async fn delete_all_directories(&self, knowledge_id: Uuid) -> Result<u64, ServerError> {
        let res = sqlx::query("DELETE FROM knowledge_directories WHERE knowledge_id = $1")
            .bind(knowledge_id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(res.rows_affected())
    }
}
