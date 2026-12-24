//! Postgres adapters for [`ChatStore`] and [`MessageStore`].
#![allow(missing_docs)]
use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use super::chats_rows::{ChatRow, MessageRow};
use crate::error::ServerError;
use crate::store::{ChatListParams, ChatRecord, ChatStore, MessageRecord, MessageStore};

pub struct PgChatStore {
    pool: PgPool,
}

impl PgChatStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ChatStore for PgChatStore {
    async fn create_chat(&self, chat: ChatRecord) -> Result<ChatRecord, ServerError> {
        sqlx::query(
            r"INSERT INTO chats (id, user_id, title, chat, current_message_id,
               folder_id, meta, created_at, updated_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(chat.id)
        .bind(chat.user_id)
        .bind(&chat.title)
        .bind(&chat.chat)
        .bind(chat.current_message_id)
        .bind(chat.folder_id)
        .bind(&chat.meta)
        .bind(chat.created_at)
        .bind(chat.updated_at)
        .execute(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(chat)
    }

    async fn list_chats(
        &self,
        user_id: Uuid,
        params: ChatListParams,
    ) -> Result<Vec<ChatRecord>, ServerError> {
        use sqlx::QueryBuilder;
        let select = r"SELECT id, user_id, title, chat, current_message_id, folder_id,
                     share_id, archived_at, meta, created_at, updated_at
              FROM chats WHERE user_id = ";
        let mut qb = QueryBuilder::new(select);
        qb.push_bind(user_id);
        match params.status.as_deref() {
            Some("archived") => {
                qb.push(" AND archived_at IS NOT NULL");
            }
            Some("all") => { /* no filter */ }
            _ => {
                qb.push(" AND archived_at IS NULL");
            }
        }
        if !params.include_pinned.unwrap_or(false) {
            qb.push(" AND (meta->>'pinned' IS NULL OR meta->>'pinned' != 'true')");
        }
        if !params.include_folders.unwrap_or(false) {
            qb.push(" AND folder_id IS NULL");
        }
        qb.push(" AND (meta->>'internal' IS NULL OR meta->>'internal' != 'true')");
        // Column names are whitelisted, not user-controlled — push() is safe.
        let sort_col = match params.sort_by.as_deref() {
            Some("title") => "title",
            Some("created_at") => "created_at",
            _ => "updated_at",
        };
        let sort_dir = match params.sort_dir.as_deref() {
            Some("asc") => "ASC",
            _ => "DESC",
        };
        qb.push(format!(" ORDER BY {sort_col} {sort_dir}, id {sort_dir}"));
        if let Some(page) = params.page {
            let limit = params.limit.unwrap_or(60).clamp(1, 60);
            let offset = (page - 1) * limit;
            qb.push(format!(" LIMIT {limit} OFFSET {offset}"));
        }
        let rows = qb
            .build_query_as::<ChatRow>()
            .fetch_all(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn get_chat(&self, id: Uuid) -> Result<Option<ChatRecord>, ServerError> {
        let row = sqlx::query_as::<_, ChatRow>(
            r"SELECT id, user_id, title, chat, current_message_id, folder_id,
                     share_id, archived_at, meta, created_at, updated_at
              FROM chats WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn update_chat(
        &self,
        id: Uuid,
        chat: ChatRecord,
    ) -> Result<Option<ChatRecord>, ServerError> {
        let row = sqlx::query_as::<_, ChatRow>(
            r"UPDATE chats SET title = $2, chat = $3, current_message_id = $4,
               folder_id = $5, meta = $6, updated_at = $7
             WHERE id = $1
             RETURNING id, user_id, title, chat, current_message_id, folder_id,
                       share_id, archived_at, meta, created_at, updated_at",
        )
        .bind(id)
        .bind(&chat.title)
        .bind(&chat.chat)
        .bind(chat.current_message_id)
        .bind(chat.folder_id)
        .bind(&chat.meta)
        .bind(chat.updated_at)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn delete_chat(&self, id: Uuid) -> Result<bool, ServerError> {
        let result = sqlx::query("DELETE FROM chats WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(result.rows_affected() > 0)
    }

    async fn archive_chat(
        &self,
        id: Uuid,
        archived: bool,
    ) -> Result<Option<ChatRecord>, ServerError> {
        let row = if archived {
            sqlx::query_as::<_, ChatRow>(
                r"UPDATE chats SET archived_at = now() WHERE id = $1
                 RETURNING id, user_id, title, chat, current_message_id, folder_id,
                           share_id, archived_at, meta, created_at, updated_at",
            )
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?
        } else {
            sqlx::query_as::<_, ChatRow>(
                r"UPDATE chats SET archived_at = NULL WHERE id = $1
                 RETURNING id, user_id, title, chat, current_message_id, folder_id,
                           share_id, archived_at, meta, created_at, updated_at",
            )
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| ServerError::Database(e.to_string()))?
        };
        Ok(row.map(Into::into))
    }

    async fn toggle_pin(&self, id: Uuid) -> Result<Option<ChatRecord>, ServerError> {
        let row = sqlx::query_as::<_, ChatRow>(
            r"WITH current AS (
                SELECT COALESCE(meta->>'pinned', 'false') AS pinned FROM chats WHERE id = $1
            )
            UPDATE chats SET meta = jsonb_set(
                COALESCE(meta, '{}'::jsonb), '{pinned}',
                CASE WHEN (SELECT pinned FROM current) = 'true'
                     THEN 'false'::jsonb ELSE 'true'::jsonb END
            )
            WHERE id = $1
            RETURNING id, user_id, title, chat, current_message_id, folder_id,
                      share_id, archived_at, meta, created_at, updated_at",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn set_folder(
        &self,
        id: Uuid,
        folder_id: Option<Uuid>,
    ) -> Result<Option<ChatRecord>, ServerError> {
        let row = sqlx::query_as::<_, ChatRow>(
            r"UPDATE chats SET folder_id = $2 WHERE id = $1
             RETURNING id, user_id, title, chat, current_message_id, folder_id,
                       share_id, archived_at, meta, created_at, updated_at",
        )
        .bind(id)
        .bind(folder_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn list_children(&self, parent_id: Uuid) -> Result<Vec<ChatRecord>, ServerError> {
        let rows = sqlx::query_as::<_, ChatRow>(
            r"SELECT id, user_id, title, chat, current_message_id, folder_id,
                     share_id, archived_at, meta, created_at, updated_at
              FROM chats WHERE meta->>'parent_id' = $1::text
              ORDER BY created_at ASC",
        )
        .bind(parent_id.to_string())
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }
}

// ── PgMessageStore ─────────────────────────────────────────────────────

pub struct PgMessageStore {
    pool: PgPool,
}

impl PgMessageStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl MessageStore for PgMessageStore {
    async fn append_message(&self, msg: MessageRecord) -> Result<MessageRecord, ServerError> {
        sqlx::query(
            r"INSERT INTO messages (id, chat_id, user_id, parent_id, role,
               content, output, model_id, files, sources, meta, usage,
               error, status_history, done, created_at, updated_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12,
                       $13, $14, $15, $16, $17)",
        )
        .bind(msg.id)
        .bind(msg.chat_id)
        .bind(msg.user_id)
        .bind(msg.parent_id)
        .bind(&msg.role)
        .bind(&msg.content)
        .bind(&msg.output)
        .bind(&msg.model_id)
        .bind(&msg.files)
        .bind(&msg.sources)
        .bind(&msg.meta)
        .bind(&msg.usage)
        .bind(&msg.error)
        .bind(&msg.status_history)
        .bind(msg.done)
        .bind(msg.created_at)
        .bind(msg.updated_at)
        .execute(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(msg)
    }

    async fn list_messages(&self, chat_id: Uuid) -> Result<Vec<MessageRecord>, ServerError> {
        let rows = sqlx::query_as::<_, MessageRow>(
            r"SELECT id, chat_id, user_id, parent_id, role, content, output,
                     model_id, files, sources, meta, usage, error,
                     status_history, done, created_at, updated_at
              FROM messages WHERE chat_id = $1 ORDER BY created_at",
        )
        .bind(chat_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn get_message(&self, id: Uuid) -> Result<Option<MessageRecord>, ServerError> {
        let row = sqlx::query_as::<_, MessageRow>(
            r"SELECT id, chat_id, user_id, parent_id, role, content, output,
                     model_id, files, sources, meta, usage, error,
                     status_history, done, created_at, updated_at
              FROM messages WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }

    async fn update_message(
        &self,
        id: Uuid,
        content: Option<serde_json::Value>,
        done: Option<bool>,
    ) -> Result<Option<MessageRecord>, ServerError> {
        let row = sqlx::query_as::<_, MessageRow>(
            r"UPDATE messages SET
               content = COALESCE($2, content),
               done = COALESCE($3, done),
               updated_at = now()
             WHERE id = $1
             RETURNING id, chat_id, user_id, parent_id, role, content, output,
                       model_id, files, sources, meta, usage, error,
                       status_history, done, created_at, updated_at",
        )
        .bind(id)
        .bind(&content)
        .bind(done)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.map(Into::into))
    }
}
