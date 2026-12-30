//! Postgres adapter for [`WorkspaceStore`] (tables `workspaces` + `workspace_resources` from
//! migration 0006 and `workspace_sessions` from migration 0009).
#![allow(missing_docs, clippy::assert_is_empty)]

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::workspaces::SessionAttachOutcome;
use crate::store::{WorkspaceRecord, WorkspaceResourceRecord, WorkspaceStore};

#[derive(Debug, sqlx::FromRow)]
pub struct WorkspaceRow {
    id: Uuid,
    user_id: Uuid,
    title: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<WorkspaceRow> for WorkspaceRecord {
    fn from(r: WorkspaceRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            title: r.title,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct WorkspaceResourceRow {
    id: Uuid,
    workspace_id: Uuid,
    path: String,
    is_main: bool,
    position: i32,
}

impl From<WorkspaceResourceRow> for WorkspaceResourceRecord {
    fn from(r: WorkspaceResourceRow) -> Self {
        Self {
            id: r.id,
            workspace_id: r.workspace_id,
            path: r.path,
            is_main: r.is_main,
            position: r.position,
        }
    }
}

fn db_err(e: &sqlx::Error) -> ServerError {
    ServerError::Database(e.to_string())
}

async fn touch_workspace(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    workspace_id: Uuid,
) -> Result<(), ServerError> {
    sqlx::query("UPDATE workspaces SET updated_at = now() WHERE id = $1")
        .bind(workspace_id)
        .execute(&mut **tx)
        .await
        .map_err(|e| db_err(&e))?;
    Ok(())
}

#[derive(Clone)]
pub struct PgWorkspaceStore {
    pool: PgPool,
}

impl PgWorkspaceStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn fetch_resources(
        &self,
        workspace_id: Uuid,
    ) -> Result<Vec<WorkspaceResourceRecord>, ServerError> {
        let rows = sqlx::query_as::<_, WorkspaceResourceRow>(
            "SELECT id, workspace_id, path, is_main, position FROM workspace_resources WHERE workspace_id = $1 ORDER BY position, id",
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }
}

#[async_trait]
impl WorkspaceStore for PgWorkspaceStore {
    async fn list(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<(WorkspaceRecord, Vec<WorkspaceResourceRecord>)>, ServerError> {
        let rows = sqlx::query_as::<_, WorkspaceRow>(
            "SELECT id, user_id, title, created_at, updated_at FROM workspaces WHERE user_id = $1 ORDER BY created_at DESC, id DESC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
        let resource_rows = if ids.is_empty() {
            Vec::new()
        } else {
            sqlx::query_as::<_, WorkspaceResourceRow>(
                "SELECT id, workspace_id, path, is_main, position FROM workspace_resources WHERE workspace_id = ANY($1) ORDER BY position, id",
            )
            .bind(&ids)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| db_err(&e))?
        };
        let mut by_workspace: HashMap<Uuid, Vec<WorkspaceResourceRecord>> = HashMap::new();
        for resource in resource_rows {
            by_workspace
                .entry(resource.workspace_id)
                .or_default()
                .push(resource.into());
        }
        Ok(rows
            .into_iter()
            .map(|row| {
                let record: WorkspaceRecord = row.into();
                let resources = by_workspace.remove(&record.id).unwrap_or_default();
                (record, resources)
            })
            .collect())
    }

    async fn get(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<(WorkspaceRecord, Vec<WorkspaceResourceRecord>)>, ServerError> {
        let row = sqlx::query_as::<_, WorkspaceRow>(
            "SELECT id, user_id, title, created_at, updated_at FROM workspaces WHERE id = $1 AND user_id = $2",
        )
        .bind(id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        let Some(row) = row else {
            return Ok(None);
        };
        let resources = self.fetch_resources(id).await?;
        Ok(Some((row.into(), resources)))
    }

    async fn create(
        &self,
        record: WorkspaceRecord,
        resources: Vec<WorkspaceResourceRecord>,
    ) -> Result<(WorkspaceRecord, Vec<WorkspaceResourceRecord>), ServerError> {
        let mut tx = self.pool.begin().await.map_err(|e| db_err(&e))?;
        let row = sqlx::query_as::<_, WorkspaceRow>(
            "INSERT INTO workspaces (id, user_id, title, created_at, updated_at) VALUES ($1, $2, $3, $4, $5) RETURNING id, user_id, title, created_at, updated_at",
        )
        .bind(record.id)
        .bind(record.user_id)
        .bind(&record.title)
        .bind(record.created_at)
        .bind(record.updated_at)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db_err(&e))?;
        let mut stored = Vec::with_capacity(resources.len());
        for (idx, resource) in resources.into_iter().enumerate() {
            let is_main = idx == 0;
            let position = i32::try_from(idx).unwrap_or(i32::MAX);
            let resource_row = sqlx::query_as::<_, WorkspaceResourceRow>(
                "INSERT INTO workspace_resources (id, workspace_id, path, is_main, position) VALUES ($1, $2, $3, $4, $5) RETURNING id, workspace_id, path, is_main, position",
            )
            .bind(resource.id)
            .bind(record.id)
            .bind(&resource.path)
            .bind(is_main)
            .bind(position)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| db_err(&e))?;
            stored.push(resource_row.into());
        }
        tx.commit().await.map_err(|e| db_err(&e))?;
        Ok((row.into(), stored))
    }

    async fn rename(
        &self,
        id: Uuid,
        user_id: Uuid,
        title: &str,
    ) -> Result<Option<WorkspaceRecord>, ServerError> {
        let row = sqlx::query_as::<_, WorkspaceRow>(
            "UPDATE workspaces SET title = $3, updated_at = now() WHERE id = $1 AND user_id = $2 RETURNING id, user_id, title, created_at, updated_at",
        )
        .bind(id)
        .bind(user_id)
        .bind(title)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(row.map(Into::into))
    }

    async fn delete(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        let result = sqlx::query("DELETE FROM workspaces WHERE id = $1 AND user_id = $2")
            .bind(id)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(|e| db_err(&e))?;
        Ok(result.rows_affected() > 0)
    }

    async fn set_resources(
        &self,
        id: Uuid,
        user_id: Uuid,
        resources: Vec<WorkspaceResourceRecord>,
    ) -> Result<Option<(WorkspaceRecord, Vec<WorkspaceResourceRecord>)>, ServerError> {
        let mut tx = self.pool.begin().await.map_err(|e| db_err(&e))?;
        let existing = sqlx::query_as::<_, WorkspaceRow>(
            "SELECT id, user_id, title, created_at, updated_at FROM workspaces WHERE id = $1 AND user_id = $2 FOR UPDATE",
        )
        .bind(id)
        .bind(user_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| db_err(&e))?;
        if existing.is_none() {
            return Ok(None);
        }
        sqlx::query("DELETE FROM workspace_resources WHERE workspace_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(&e))?;
        let mut stored = Vec::with_capacity(resources.len());
        for (idx, resource) in resources.into_iter().enumerate() {
            let is_main = idx == 0;
            let position = i32::try_from(idx).unwrap_or(i32::MAX);
            let resource_row = sqlx::query_as::<_, WorkspaceResourceRow>(
                "INSERT INTO workspace_resources (id, workspace_id, path, is_main, position) VALUES ($1, $2, $3, $4, $5) RETURNING id, workspace_id, path, is_main, position",
            )
            .bind(resource.id)
            .bind(id)
            .bind(&resource.path)
            .bind(is_main)
            .bind(position)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| db_err(&e))?;
            stored.push(resource_row.into());
        }
        let updated = sqlx::query_as::<_, WorkspaceRow>(
            "UPDATE workspaces SET updated_at = now() WHERE id = $1 RETURNING id, user_id, title, created_at, updated_at",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db_err(&e))?;
        tx.commit().await.map_err(|e| db_err(&e))?;
        Ok(Some((updated.into(), stored)))
    }

    async fn list_session_ids(&self, workspace_id: Uuid) -> Result<Vec<Uuid>, ServerError> {
        let ids = sqlx::query_scalar::<_, Uuid>(
            "SELECT session_id FROM workspace_sessions WHERE workspace_id = $1 ORDER BY seq DESC",
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok(ids)
    }

    async fn attach_session(
        &self,
        workspace_id: Uuid,
        session_id: Uuid,
    ) -> Result<SessionAttachOutcome, ServerError> {
        let mut tx = self.pool.begin().await.map_err(|e| db_err(&e))?;
        let owner = sqlx::query_scalar::<_, Uuid>(
            "SELECT workspace_id FROM workspace_sessions WHERE session_id = $1 FOR UPDATE",
        )
        .bind(session_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| db_err(&e))?;
        let outcome = match owner {
            Some(owner) if owner == workspace_id => SessionAttachOutcome::Attached,
            Some(owner) => SessionAttachOutcome::OwnedElsewhere(owner),
            None => {
                let inserted = sqlx::query(
                    "INSERT INTO workspace_sessions (workspace_id, session_id) VALUES ($1, $2) \
                     ON CONFLICT (session_id) DO NOTHING",
                )
                .bind(workspace_id)
                .bind(session_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| db_err(&e))?;
                if inserted.rows_affected() == 1 {
                    touch_workspace(&mut tx, workspace_id).await?;
                    SessionAttachOutcome::Attached
                } else {
                    let owner = sqlx::query_scalar::<_, Uuid>(
                        "SELECT workspace_id FROM workspace_sessions WHERE session_id = $1",
                    )
                    .bind(session_id)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(|e| db_err(&e))?;
                    if owner == workspace_id {
                        SessionAttachOutcome::Attached
                    } else {
                        SessionAttachOutcome::OwnedElsewhere(owner)
                    }
                }
            }
        };
        tx.commit().await.map_err(|e| db_err(&e))?;
        Ok(outcome)
    }

    async fn detach_session(
        &self,
        workspace_id: Uuid,
        session_id: Uuid,
    ) -> Result<bool, ServerError> {
        let mut tx = self.pool.begin().await.map_err(|e| db_err(&e))?;
        let removed = sqlx::query(
            "DELETE FROM workspace_sessions WHERE workspace_id = $1 AND session_id = $2",
        )
        .bind(workspace_id)
        .bind(session_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err(&e))?
        .rows_affected()
            > 0;
        if removed {
            touch_workspace(&mut tx, workspace_id).await?;
        }
        tx.commit().await.map_err(|e| db_err(&e))?;
        Ok(removed)
    }
}
