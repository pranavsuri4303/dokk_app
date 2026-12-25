#![allow(missing_docs)]
use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::infra::prompts_rows::{PromptHistoryRow, PromptRow};
use crate::store::{PromptHistoryRecord, PromptRecord, PromptStore};

#[derive(Clone)]
pub struct PgPromptStore {
    pool: PgPool,
}

impl PgPromptStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

// Per-user command uniqueness (UNIQUE(user_id, command)) surfaces as 23505.
fn map_db(e: &sqlx::Error) -> ServerError {
    if let sqlx::Error::Database(d) = e {
        if d.code().as_deref() == Some("23505") {
            return ServerError::Conflict("command already taken".into());
        }
    }
    ServerError::Database(e.to_string())
}

#[async_trait]
impl PromptStore for PgPromptStore {
    async fn get_prompt(&self, id: Uuid) -> Result<Option<PromptRecord>, ServerError> {
        let row = sqlx::query_as::<_, PromptRow>(
            "SELECT id, user_id, command, name, content, data, meta, is_active, version_id, created_at, updated_at FROM prompts WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| map_db(&e))?;
        Ok(row.map(Into::into))
    }

    async fn get_prompt_by_command(
        &self,
        user_id: Uuid,
        command: &str,
    ) -> Result<Option<PromptRecord>, ServerError> {
        let row = sqlx::query_as::<_, PromptRow>(
            "SELECT id, user_id, command, name, content, data, meta, is_active, version_id, created_at, updated_at FROM prompts WHERE user_id = $1 AND command = $2",
        )
        .bind(user_id)
        .bind(command)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| map_db(&e))?;
        Ok(row.map(Into::into))
    }

    async fn list_prompts(&self, user_id: Uuid) -> Result<Vec<PromptRecord>, ServerError> {
        let rows = sqlx::query_as::<_, PromptRow>(
            "SELECT id, user_id, command, name, content, data, meta, is_active, version_id, created_at, updated_at FROM prompts WHERE user_id = $1 AND is_active ORDER BY updated_at DESC, id DESC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| map_db(&e))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn create_prompt(&self, record: PromptRecord) -> Result<PromptRecord, ServerError> {
        let row = sqlx::query_as::<_, PromptRow>(
            "INSERT INTO prompts (id, user_id, command, name, content, data, meta, is_active, version_id, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) RETURNING id, user_id, command, name, content, data, meta, is_active, version_id, created_at, updated_at",
        )
        .bind(record.id)
        .bind(record.user_id)
        .bind(&record.command)
        .bind(&record.name)
        .bind(&record.content)
        .bind(&record.data)
        .bind(&record.meta)
        .bind(record.is_active)
        .bind(record.version_id)
        .bind(record.created_at)
        .bind(record.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| map_db(&e))?;
        Ok(row.into())
    }

    async fn save_prompt(&self, record: PromptRecord) -> Result<PromptRecord, ServerError> {
        let row = sqlx::query_as::<_, PromptRow>(
            "UPDATE prompts SET command = $3, name = $4, content = $5, data = $6, meta = $7, is_active = $8, version_id = $9, updated_at = $10 WHERE id = $1 AND user_id = $2 RETURNING id, user_id, command, name, content, data, meta, is_active, version_id, created_at, updated_at",
        )
        .bind(record.id)
        .bind(record.user_id)
        .bind(&record.command)
        .bind(&record.name)
        .bind(&record.content)
        .bind(&record.data)
        .bind(&record.meta)
        .bind(record.is_active)
        .bind(record.version_id)
        .bind(record.updated_at)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| map_db(&e))?
        .ok_or_else(|| ServerError::NotFound("prompt not found".into()))?;
        Ok(row.into())
    }

    async fn delete_prompt(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        let result = sqlx::query("DELETE FROM prompts WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(|e| map_db(&e))?;
        Ok(result.rows_affected() > 0)
    }

    async fn create_history_entry(
        &self,
        entry: PromptHistoryRecord,
    ) -> Result<PromptHistoryRecord, ServerError> {
        let row = sqlx::query_as::<_, PromptHistoryRow>(
            "INSERT INTO prompt_history (id, prompt_id, parent_id, snapshot, user_id, commit_message, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id, prompt_id, parent_id, snapshot, user_id, commit_message, created_at",
        )
        .bind(entry.id)
        .bind(entry.prompt_id)
        .bind(entry.parent_id)
        .bind(&entry.snapshot)
        .bind(entry.user_id)
        .bind(&entry.commit_message)
        .bind(entry.created_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| map_db(&e))?;
        Ok(row.into())
    }

    async fn get_history_entry(
        &self,
        id: Uuid,
    ) -> Result<Option<PromptHistoryRecord>, ServerError> {
        let row = sqlx::query_as::<_, PromptHistoryRow>(
            "SELECT id, prompt_id, parent_id, snapshot, user_id, commit_message, created_at FROM prompt_history WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| map_db(&e))?;
        Ok(row.map(Into::into))
    }

    async fn latest_history_entry(
        &self,
        prompt_id: Uuid,
    ) -> Result<Option<PromptHistoryRecord>, ServerError> {
        let row = sqlx::query_as::<_, PromptHistoryRow>(
            "SELECT id, prompt_id, parent_id, snapshot, user_id, commit_message, created_at FROM prompt_history WHERE prompt_id = $1 ORDER BY created_at DESC, id DESC LIMIT 1",
        )
        .bind(prompt_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| map_db(&e))?;
        Ok(row.map(Into::into))
    }

    async fn list_history(
        &self,
        prompt_id: Uuid,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<PromptHistoryRecord>, ServerError> {
        let rows = sqlx::query_as::<_, PromptHistoryRow>(
            "SELECT id, prompt_id, parent_id, snapshot, user_id, commit_message, created_at FROM prompt_history WHERE prompt_id = $1 ORDER BY created_at DESC, id DESC LIMIT $2 OFFSET $3",
        )
        .bind(prompt_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| map_db(&e))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn delete_history_entry(&self, id: Uuid, prompt_id: Uuid) -> Result<bool, ServerError> {
        let mut tx = self.pool.begin().await.map_err(|e| map_db(&e))?;
        let row = sqlx::query_as::<_, PromptHistoryRow>(
            "SELECT id, prompt_id, parent_id, snapshot, user_id, commit_message, created_at FROM prompt_history WHERE id = $1 AND prompt_id = $2",
        )
        .bind(id)
        .bind(prompt_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| map_db(&e))?;
        let Some(entry) = row else {
            return Ok(false);
        };
        sqlx::query("UPDATE prompt_history SET parent_id = $2 WHERE parent_id = $1")
            .bind(id)
            .bind(entry.parent_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| map_db(&e))?;
        sqlx::query("DELETE FROM prompt_history WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| map_db(&e))?;
        tx.commit().await.map_err(|e| map_db(&e))?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::require_db;
    use crate::store::PromptStore;
    use chrono::Utc;
    use serde_json::json;

    async fn test_pool(url: &str) -> PgPool {
        static MIGRATED: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();
        let pool = PgPool::connect(url).await.unwrap();
        MIGRATED
            .get_or_init(|| async {
                sqlx::migrate!("./migrations")
                    .run(&pool)
                    .await
                    .expect("migrate");
            })
            .await;
        pool
    }

    fn rec(uid: Uuid, command: &str) -> PromptRecord {
        let now = Utc::now();
        PromptRecord {
            id: Uuid::now_v7(),
            user_id: uid,
            command: command.into(),
            name: "PG Prompt".into(),
            content: "v1".into(),
            data: json!({"t": 0.2}),
            meta: json!({}),
            is_active: true,
            version_id: None,
            created_at: now,
            updated_at: now,
        }
    }

    fn hist(pid: Uuid, uid: Uuid, parent: Option<Uuid>, content: &str) -> PromptHistoryRecord {
        PromptHistoryRecord {
            id: Uuid::now_v7(),
            prompt_id: pid,
            parent_id: parent,
            snapshot: json!({"content": content}),
            user_id: uid,
            commit_message: Some("commit".into()),
            created_at: Utc::now(),
        }
    }

    #[tokio::test]
    async fn pg_prompt_create_get_list_save() {
        let url = require_db!();
        let pool = test_pool(&url).await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgPromptStore::new(pool);
        let created = store.create_prompt(rec(uid, "summarize")).await.unwrap();
        assert_eq!(created.data, json!({"t": 0.2}));
        let found = store.get_prompt(created.id).await.unwrap().unwrap();
        assert_eq!(found.command, "summarize");
        assert_eq!(store.list_prompts(uid).await.unwrap().len(), 1);

        let mut saved = found.clone();
        saved.content = "v2".into();
        saved.is_active = false;
        let updated = store.save_prompt(saved).await.unwrap();
        assert_eq!(updated.content, "v2");
        assert_eq!(store.list_prompts(uid).await.unwrap().len(), 0);
        assert!(store.delete_prompt(created.id, uid).await.unwrap());
        assert!(store.get_prompt(created.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn pg_prompt_command_unique_per_user() {
        let url = require_db!();
        let pool = test_pool(&url).await;
        let (u1, u2) = (Uuid::now_v7(), Uuid::now_v7());
        crate::infra::insert_test_user(&pool, u1).await;
        crate::infra::insert_test_user(&pool, u2).await;
        let store = PgPromptStore::new(pool);
        let first = store.create_prompt(rec(u1, "cmd")).await.unwrap();
        assert!(matches!(
            store.create_prompt(rec(u1, "cmd")).await,
            Err(ServerError::Conflict(_))
        ));
        assert!(store.create_prompt(rec(u2, "cmd")).await.is_ok());
        let mut renamed = first.clone();
        renamed.command = "other".into();
        store.create_prompt(rec(u1, "other")).await.unwrap();
        assert!(matches!(
            store.save_prompt(renamed).await,
            Err(ServerError::Conflict(_))
        ));
    }

    #[tokio::test]
    async fn pg_prompt_ownership_enforced() {
        let url = require_db!();
        let pool = test_pool(&url).await;
        let (u1, u2) = (Uuid::now_v7(), Uuid::now_v7());
        crate::infra::insert_test_user(&pool, u1).await;
        crate::infra::insert_test_user(&pool, u2).await;
        let store = PgPromptStore::new(pool);
        let created = store.create_prompt(rec(u1, "mine")).await.unwrap();
        let mut hijack = created.clone();
        hijack.user_id = u2;
        assert!(matches!(
            store.save_prompt(hijack).await,
            Err(ServerError::NotFound(_))
        ));
        assert!(!store.delete_prompt(created.id, u2).await.unwrap());
    }

    #[tokio::test]
    async fn pg_prompt_history_chain_reparent_cascade() {
        let url = require_db!();
        let pool = test_pool(&url).await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgPromptStore::new(pool);
        let prompt = store.create_prompt(rec(uid, "hist")).await.unwrap();
        let e1 = store
            .create_history_entry(hist(prompt.id, uid, None, "v1"))
            .await
            .unwrap();
        let e2 = store
            .create_history_entry(hist(prompt.id, uid, Some(e1.id), "v2"))
            .await
            .unwrap();
        let e3 = store
            .create_history_entry(hist(prompt.id, uid, Some(e2.id), "v3"))
            .await
            .unwrap();
        assert_eq!(
            store
                .latest_history_entry(prompt.id)
                .await
                .unwrap()
                .unwrap()
                .id,
            e3.id
        );
        let list = store.list_history(prompt.id, 20, 0).await.unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].id, e3.id);
        assert_eq!(
            store.list_history(prompt.id, 1, 1).await.unwrap()[0].id,
            e2.id
        );

        assert!(store.delete_history_entry(e2.id, prompt.id).await.unwrap());
        let reparented = store.get_history_entry(e3.id).await.unwrap().unwrap();
        assert_eq!(reparented.parent_id, Some(e1.id));

        store.delete_prompt(prompt.id, uid).await.unwrap();
        assert!(store.get_history_entry(e1.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn pg_prompt_version_pointer_roundtrip() {
        let url = require_db!();
        let pool = test_pool(&url).await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let store = PgPromptStore::new(pool);
        let prompt = store.create_prompt(rec(uid, "ver")).await.unwrap();
        let e1 = store
            .create_history_entry(hist(prompt.id, uid, None, "v1"))
            .await
            .unwrap();
        let mut saved = prompt.clone();
        saved.version_id = Some(e1.id);
        let updated = store.save_prompt(saved).await.unwrap();
        assert_eq!(updated.version_id, Some(e1.id));
    }
}
