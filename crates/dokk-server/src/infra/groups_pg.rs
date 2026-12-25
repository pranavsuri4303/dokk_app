#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::Utc;
use sqlx::{AssertSqlSafe, PgPool};
use uuid::Uuid;

use crate::error::ServerError;
use crate::infra::groups_rows::{AccessGrantRow, GroupRow, GroupSummaryRow};
use crate::store::access_grants::normalize_grants;
use crate::store::{
    AccessGrantInput, AccessGrantRecord, AccessGrantStore, GroupRecord, GroupStore, GroupSummary,
    GroupUpdate,
};

const G_COLS: &str = "id, parent_group_id, user_id, name, COALESCE(description, '') AS description, permissions, created_at, updated_at";
const G_COLS_G: &str = "g.id, g.parent_group_id, g.user_id, g.name, COALESCE(g.description, '') AS description, g.permissions, g.created_at, g.updated_at";
const GRANT_COLS: &str =
    "id, resource_type, resource_id, principal_type, principal_id, permission, created_at";

#[allow(clippy::needless_pass_by_value)]
fn db_err(e: sqlx::Error) -> ServerError {
    ServerError::Database(e.to_string())
}

#[derive(Clone)]
pub struct PgGroupStore {
    pool: PgPool,
}

impl PgGroupStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl GroupStore for PgGroupStore {
    async fn list_groups(&self, member_id: Option<Uuid>) -> Result<Vec<GroupSummary>, ServerError> {
        let count_col =
            "(SELECT COUNT(*) FROM group_members m WHERE m.group_id = g.id) AS member_count";
        let rows: Vec<GroupSummaryRow> = match member_id {
            None => {
                let sql = format!(
                    "SELECT {G_COLS_G}, {count_col} FROM groups g ORDER BY g.updated_at DESC"
                );
                sqlx::query_as(AssertSqlSafe(sql))
                    .fetch_all(&self.pool)
                    .await
                    .map_err(db_err)?
            }
            Some(uid) => {
                let sql = format!(
                    "WITH RECURSIVE member_groups AS (SELECT group_id AS id FROM group_members WHERE user_id = $1 UNION SELECT g.parent_group_id FROM groups g JOIN member_groups mg ON g.id = mg.id WHERE g.parent_group_id IS NOT NULL) SELECT {G_COLS_G}, {count_col} FROM groups g WHERE g.id IN (SELECT id FROM member_groups) ORDER BY g.updated_at DESC"
                );
                sqlx::query_as(AssertSqlSafe(sql))
                    .bind(uid)
                    .fetch_all(&self.pool)
                    .await
                    .map_err(db_err)?
            }
        };
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn get_group(&self, id: Uuid) -> Result<Option<GroupRecord>, ServerError> {
        let row = sqlx::query_as::<_, GroupRow>(AssertSqlSafe(format!(
            "SELECT {G_COLS} FROM groups WHERE id = $1"
        )))
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(row.map(Into::into))
    }

    async fn create_group(&self, record: GroupRecord) -> Result<GroupRecord, ServerError> {
        let sql = format!("INSERT INTO groups (id, parent_group_id, user_id, name, description, permissions, created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING {G_COLS}");
        let row = sqlx::query_as::<_, GroupRow>(AssertSqlSafe(sql))
            .bind(record.id)
            .bind(record.parent_group_id)
            .bind(record.user_id)
            .bind(&record.name)
            .bind(&record.description)
            .bind(&record.permissions)
            .bind(record.created_at)
            .bind(record.updated_at)
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(row.into())
    }

    async fn update_group(
        &self,
        id: Uuid,
        update: GroupUpdate,
    ) -> Result<GroupRecord, ServerError> {
        let (parent_set, parent) = match update.parent_group_id {
            None => (false, None),
            Some(parent) => (true, parent),
        };
        let sql = format!("UPDATE groups SET name = $2, description = $3, parent_group_id = CASE WHEN $4 THEN $5 ELSE parent_group_id END, permissions = COALESCE($6, permissions), updated_at = now() WHERE id = $1 RETURNING {G_COLS}");
        let row = sqlx::query_as::<_, GroupRow>(AssertSqlSafe(sql))
            .bind(id)
            .bind(&update.name)
            .bind(&update.description)
            .bind(parent_set)
            .bind(parent)
            .bind(&update.permissions)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?
            .ok_or_else(|| ServerError::NotFound("group not found".into()))?;
        Ok(row.into())
    }

    async fn delete_group(&self, id: Uuid) -> Result<bool, ServerError> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let parent = sqlx::query_scalar::<_, Option<Uuid>>(
            "SELECT parent_group_id FROM groups WHERE id = $1 FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?;
        let Some(parent) = parent else {
            return Ok(false);
        };
        sqlx::query(
            "UPDATE groups SET parent_group_id = $2, updated_at = now() WHERE parent_group_id = $1",
        )
        .bind(id)
        .bind(parent)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        sqlx::query("DELETE FROM group_members WHERE group_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        sqlx::query("DELETE FROM groups WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        Ok(true)
    }

    async fn list_member_ids(&self, group_id: Uuid) -> Result<Vec<Uuid>, ServerError> {
        sqlx::query_scalar(
            "SELECT user_id FROM group_members WHERE group_id = $1 ORDER BY created_at, id",
        )
        .bind(group_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)
    }

    async fn add_members(
        &self,
        group_id: Uuid,
        user_ids: &[Uuid],
    ) -> Result<GroupRecord, ServerError> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let exists =
            sqlx::query_scalar::<_, Uuid>("SELECT id FROM groups WHERE id = $1 FOR UPDATE")
                .bind(group_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db_err)?;
        if exists.is_none() {
            return Err(ServerError::NotFound("group not found".into()));
        }
        if !user_ids.is_empty() {
            for uid in user_ids {
                sqlx::query("INSERT INTO group_members (id, group_id, user_id, created_at) SELECT $1, $2, $3, now() WHERE NOT EXISTS (SELECT 1 FROM group_members WHERE group_id = $2 AND user_id = $3)")
                    .bind(Uuid::now_v7())
                    .bind(group_id)
                    .bind(uid)
                    .execute(&mut *tx)
                    .await
                    .map_err(db_err)?;
            }
            sqlx::query("UPDATE groups SET updated_at = now() WHERE id = $1")
                .bind(group_id)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
        }
        let row = sqlx::query_as::<_, GroupRow>(AssertSqlSafe(format!(
            "SELECT {G_COLS} FROM groups WHERE id = $1"
        )))
        .bind(group_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        Ok(row.into())
    }

    async fn remove_members(
        &self,
        group_id: Uuid,
        user_ids: &[Uuid],
    ) -> Result<GroupRecord, ServerError> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let exists =
            sqlx::query_scalar::<_, Uuid>("SELECT id FROM groups WHERE id = $1 FOR UPDATE")
                .bind(group_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db_err)?;
        if exists.is_none() {
            return Err(ServerError::NotFound("group not found".into()));
        }
        sqlx::query("DELETE FROM group_members WHERE group_id = $1 AND user_id = ANY($2)")
            .bind(group_id)
            .bind(user_ids)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        let row = sqlx::query_as::<_, GroupRow>(AssertSqlSafe(format!(
            "UPDATE groups SET updated_at = now() WHERE id = $1 RETURNING {G_COLS}"
        )))
        .bind(group_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        Ok(row.into())
    }

    async fn member_count(&self, group_id: Uuid) -> Result<i64, ServerError> {
        sqlx::query_scalar("SELECT COUNT(*) FROM group_members WHERE group_id = $1")
            .bind(group_id)
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)
    }

    async fn ancestor_ids(&self, group_id: Uuid) -> Result<Vec<Uuid>, ServerError> {
        sqlx::query_scalar("WITH RECURSIVE chain AS (SELECT id, parent_group_id FROM groups WHERE id = $1 UNION SELECT g.id, g.parent_group_id FROM groups g JOIN chain c ON g.id = c.parent_group_id) SELECT id FROM chain")
            .bind(group_id)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)
    }

    async fn user_is_member(&self, group_id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        sqlx::query_scalar("WITH RECURSIVE ancestors AS (SELECT group_id AS id FROM group_members WHERE user_id = $2 UNION SELECT g.parent_group_id FROM groups g JOIN ancestors a ON g.id = a.id WHERE g.parent_group_id IS NOT NULL) SELECT EXISTS (SELECT 1 FROM ancestors WHERE id = $1)")
            .bind(group_id)
            .bind(user_id)
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)
    }
}

#[derive(Clone)]
pub struct PgAccessGrantStore {
    pool: PgPool,
}

impl PgAccessGrantStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AccessGrantStore for PgAccessGrantStore {
    async fn list_grants(
        &self,
        resource_type: &str,
        resource_id: Uuid,
    ) -> Result<Vec<AccessGrantRecord>, ServerError> {
        let sql = format!("SELECT {GRANT_COLS} FROM access_grants WHERE resource_type = $1 AND resource_id = $2 ORDER BY created_at, id");
        let rows = sqlx::query_as::<_, AccessGrantRow>(AssertSqlSafe(sql))
            .bind(resource_type)
            .bind(resource_id.to_string())
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn replace_grants(
        &self,
        resource_type: &str,
        resource_id: Uuid,
        grants: Vec<AccessGrantInput>,
    ) -> Result<Vec<AccessGrantRecord>, ServerError> {
        let normalized = normalize_grants(grants);
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query("DELETE FROM access_grants WHERE resource_type = $1 AND resource_id = $2")
            .bind(resource_type)
            .bind(resource_id.to_string())
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        let now = Utc::now();
        let mut created = Vec::with_capacity(normalized.len());
        for input in normalized {
            let id = Uuid::now_v7();
            sqlx::query("INSERT INTO access_grants (id, resource_type, resource_id, principal_type, principal_id, permission, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7)")
                .bind(id)
                .bind(resource_type)
                .bind(resource_id.to_string())
                .bind(&input.principal_type)
                .bind(&input.principal_id)
                .bind(&input.permission)
                .bind(now)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
            created.push(AccessGrantRecord {
                id,
                resource_type: resource_type.to_string(),
                resource_id,
                principal_type: input.principal_type,
                principal_id: input.principal_id,
                permission: input.permission,
                created_at: now,
            });
        }
        tx.commit().await.map_err(db_err)?;
        Ok(created)
    }

    async fn delete_grants_for_principal(
        &self,
        principal_type: &str,
        principal_id: &str,
    ) -> Result<u64, ServerError> {
        let result = sqlx::query(
            "DELETE FROM access_grants WHERE principal_type = $1 AND principal_id = $2",
        )
        .bind(principal_type)
        .bind(principal_id)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(result.rows_affected())
    }
}
