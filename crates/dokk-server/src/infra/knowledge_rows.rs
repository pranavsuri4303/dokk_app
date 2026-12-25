#![allow(missing_docs)]
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::store::knowledge::{
    KnowledgeDirectoryRecord, KnowledgeFileLink, KnowledgeFilter, KnowledgeListItem,
    KnowledgeListQuery, KnowledgePermission, KnowledgeRecord, KnowledgeScope,
};
use crate::store::knowledge_chunks::ChunkHit;

const K_COLS: &str = "k.id, k.user_id, k.name, COALESCE(k.description, '') AS description, k.meta, k.created_at, k.updated_at";
const D_COLS: &str = "id, knowledge_id, parent_id, name, user_id, created_at, updated_at";
const L_COLS: &str = "id, knowledge_id, file_id, directory_id, user_id, created_at, updated_at";

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct KnowledgeRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub description: String,
    pub meta: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<KnowledgeRow> for KnowledgeRecord {
    fn from(r: KnowledgeRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            name: r.name,
            description: r.description,
            meta: r.meta,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct KnowledgeItemRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub description: String,
    pub meta: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub file_count: i64,
}

impl From<KnowledgeItemRow> for KnowledgeListItem {
    fn from(r: KnowledgeItemRow) -> Self {
        Self {
            knowledge: KnowledgeRecord {
                id: r.id,
                user_id: r.user_id,
                name: r.name,
                description: r.description,
                meta: r.meta,
                created_at: r.created_at,
                updated_at: r.updated_at,
            },
            file_count: r.file_count,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct DirectoryRow {
    pub id: Uuid,
    pub knowledge_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub name: String,
    pub user_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<DirectoryRow> for KnowledgeDirectoryRecord {
    fn from(r: DirectoryRow) -> Self {
        Self {
            id: r.id,
            knowledge_id: r.knowledge_id,
            parent_id: r.parent_id,
            name: r.name,
            user_id: r.user_id,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct LinkRow {
    pub id: Uuid,
    pub knowledge_id: Uuid,
    pub file_id: Uuid,
    pub directory_id: Option<Uuid>,
    pub user_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<LinkRow> for KnowledgeFileLink {
    fn from(r: LinkRow) -> Self {
        Self {
            id: r.id,
            knowledge_id: r.knowledge_id,
            file_id: r.file_id,
            directory_id: r.directory_id,
            user_id: r.user_id,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct ChunkHitRow {
    pub chunk_id: Uuid,
    pub file_id: Uuid,
    pub knowledge_id: Uuid,
    pub chunk_index: i32,
    pub content: String,
    pub score: f64,
}

impl From<ChunkHitRow> for ChunkHit {
    fn from(r: ChunkHitRow) -> Self {
        Self {
            chunk_id: r.chunk_id,
            file_id: r.file_id,
            knowledge_id: r.knowledge_id,
            chunk_index: r.chunk_index,
            content: r.content,
            score: r.score,
        }
    }
}

pub(crate) const KNOWLEDGE_COLS: &str = K_COLS;
pub(crate) const DIRECTORY_COLS: &str = D_COLS;
pub(crate) const LINK_COLS: &str = L_COLS;

/// Dynamic SQL bind values for the knowledge list/filter queries.
#[derive(Clone)]
pub(crate) enum Bind {
    Text(String),
    Uuid(Uuid),
    UuidList(Vec<Uuid>),
    StrList(Vec<String>),
    I64(i64),
}

type PgQuery<'q, O> = sqlx::query::QueryAs<'q, sqlx::Postgres, O, sqlx::postgres::PgArguments>;

pub(crate) fn bind_all<'q, O>(mut q: PgQuery<'q, O>, binds: &[Bind]) -> PgQuery<'q, O>
where
    O: for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow>,
{
    for b in binds {
        q = match b {
            Bind::Text(s) => q.bind(s.clone()),
            Bind::Uuid(u) => q.bind(*u),
            Bind::UuidList(v) => q.bind(v.clone()),
            Bind::StrList(v) => q.bind(v.clone()),
            Bind::I64(n) => q.bind(*n),
        };
    }
    q
}

pub(crate) fn push(binds: &mut Vec<Bind>, b: Bind) -> String {
    binds.push(b);
    format!("${}", binds.len())
}

fn like_contains(q: &str) -> String {
    let mut out = String::with_capacity(q.len() + 2);
    out.push('%');
    for ch in q.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('%');
    out
}

fn grant_exists(binds: &mut Vec<Bind>, scope: &KnowledgeScope, perm: &str) -> String {
    let p_perm = push(binds, Bind::Text(perm.to_string()));
    let p_me = push(binds, Bind::Text(scope.user_id.to_string()));
    let groups: Vec<String> = scope.group_ids.iter().map(ToString::to_string).collect();
    let p_groups = push(binds, Bind::StrList(groups));
    format!(
        "EXISTS (SELECT 1 FROM access_grants g WHERE g.resource_type = 'knowledge' AND g.resource_id = k.id::text AND g.permission = {p_perm} AND ((g.principal_type = 'user' AND (g.principal_id = '*' OR g.principal_id = {p_me})) OR (g.principal_type = 'group' AND g.principal_id = ANY({p_groups})) OR (g.principal_type = 'anyone' AND g.principal_id = '*')))"
    )
}

pub(crate) fn visibility_sql(
    binds: &mut Vec<Bind>,
    scope: &KnowledgeScope,
    permission: KnowledgePermission,
) -> String {
    if permission == KnowledgePermission::ReadOnly {
        if scope.bypass {
            return "FALSE".to_string();
        }
        let p_me = push(binds, Bind::Uuid(scope.user_id));
        let read = grant_exists(binds, scope, "read");
        let write = grant_exists(binds, scope, "write");
        return format!("(k.user_id <> {p_me} AND {read} AND NOT {write})");
    }
    if scope.bypass {
        return "TRUE".to_string();
    }
    let p_me = push(binds, Bind::Uuid(scope.user_id));
    let perm = if permission == KnowledgePermission::Write {
        "write"
    } else {
        "read"
    };
    let grant = grant_exists(binds, scope, perm);
    format!("(k.user_id = {p_me} OR {grant})")
}

pub(crate) fn where_clause(query: &KnowledgeListQuery) -> (String, Vec<Bind>) {
    let scope = &query.scope;
    let filter: &KnowledgeFilter = &query.filter;
    let permission = filter.permission.unwrap_or(KnowledgePermission::Read);
    let mut binds = Vec::new();
    let mut clauses = vec![visibility_sql(&mut binds, scope, permission)];
    if let Some(q) = filter.query.as_deref() {
        let p_q = push(&mut binds, Bind::Text(like_contains(q)));
        let p_owners = push(&mut binds, Bind::UuidList(filter.owner_match_ids.clone()));
        clauses.push(format!(
            "(k.name ILIKE {p_q} ESCAPE '\\' OR COALESCE(k.description, '') ILIKE {p_q} ESCAPE '\\' OR k.user_id = ANY({p_owners}))"
        ));
    }
    match filter.view_option.as_deref() {
        Some("created") => clauses.push(format!(
            "k.user_id = {}",
            push(&mut binds, Bind::Uuid(scope.user_id))
        )),
        Some("shared") => clauses.push(format!(
            "k.user_id <> {}",
            push(&mut binds, Bind::Uuid(scope.user_id))
        )),
        _ => {}
    }
    match filter.source.as_deref() {
        Some("external") => clauses.push("(k.meta->>'source') = 'external'".to_string()),
        Some("local") => {
            clauses.push("COALESCE(k.meta->>'source', '') <> 'external'".to_string());
        }
        _ => {}
    }
    if !filter.owner_ids.is_empty() {
        let p_ids = push(&mut binds, Bind::UuidList(filter.owner_ids.clone()));
        clauses.push(format!("k.user_id = ANY({p_ids})"));
    }
    (clauses.join(" AND "), binds)
}

#[derive(sqlx::FromRow)]
struct CountRow {
    total: i64,
}

/// Shared list/search query for [`crate::infra::knowledge_pg::PgKnowledgeStore`].
pub(crate) async fn search_knowledge(
    pool: &sqlx::PgPool,
    query: KnowledgeListQuery,
) -> Result<(Vec<KnowledgeListItem>, i64), crate::error::ServerError> {
    let (where_sql, mut binds) = where_clause(&query);
    let count_sql = format!("SELECT COUNT(*) AS total FROM knowledge k WHERE {where_sql}");
    let count_row = bind_all(
        sqlx::query_as::<_, CountRow>(sqlx::AssertSqlSafe(count_sql)),
        &binds,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| crate::error::ServerError::Database(e.to_string()))?;
    let order_col = match query.filter.order_by.as_deref() {
        Some("name") => "k.name",
        Some("created_at") => "k.created_at",
        _ => "k.updated_at",
    };
    let direction = if query.filter.direction.as_deref() == Some("asc") {
        "ASC"
    } else {
        "DESC"
    };
    let p_skip = push(&mut binds, Bind::I64(query.skip.max(0)));
    let p_limit = push(&mut binds, Bind::I64(query.limit.max(0)));
    let items_sql = format!(
        "SELECT {K_COLS}, (SELECT COUNT(*) FROM knowledge_files kf WHERE kf.knowledge_id = k.id) AS file_count FROM knowledge k WHERE {where_sql} ORDER BY {order_col} {direction}, k.id ASC OFFSET {p_skip} LIMIT {p_limit}"
    );
    let rows = bind_all(
        sqlx::query_as::<_, KnowledgeItemRow>(sqlx::AssertSqlSafe(items_sql)),
        &binds,
    )
    .fetch_all(pool)
    .await
    .map_err(|e| crate::error::ServerError::Database(e.to_string()))?;
    Ok((rows.into_iter().map(Into::into).collect(), count_row.total))
}

/// Delete a knowledge directory subtree inside one transaction; with
/// `move_files` links reparent to `root_parent`, otherwise they are removed and
/// their file ids returned (`routers/knowledge.py:2504-2551`).
pub(crate) async fn delete_directory(
    pool: &sqlx::PgPool,
    knowledge_id: Uuid,
    root_parent: Option<Uuid>,
    dir_id: Uuid,
    move_files: bool,
) -> Result<Vec<Uuid>, crate::error::ServerError> {
    let db_err = |e: sqlx::Error| crate::error::ServerError::Database(e.to_string());
    let mut tx = pool.begin().await.map_err(db_err)?;
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "WITH RECURSIVE sub AS (SELECT id, parent_id FROM knowledge_directories WHERE id = $1 AND knowledge_id = $2 UNION SELECT d.id, d.parent_id FROM knowledge_directories d JOIN sub s ON d.parent_id = s.id WHERE d.knowledge_id = $2) SELECT id FROM sub",
    )
    .bind(dir_id)
    .bind(knowledge_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(db_err)?;
    let file_ids: Vec<Uuid> = if move_files {
        sqlx::query(
            "UPDATE knowledge_files SET directory_id = $3, updated_at = now() WHERE knowledge_id = $1 AND directory_id = ANY($2)",
        )
        .bind(knowledge_id)
        .bind(&ids)
        .bind(root_parent)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        Vec::new()
    } else {
        sqlx::query_scalar(
            "DELETE FROM knowledge_files WHERE knowledge_id = $1 AND directory_id = ANY($2) RETURNING file_id",
        )
        .bind(knowledge_id)
        .bind(&ids)
        .fetch_all(&mut *tx)
        .await
        .map_err(db_err)?
    };
    sqlx::query("DELETE FROM knowledge_directories WHERE knowledge_id = $1 AND id = ANY($2)")
        .bind(knowledge_id)
        .bind(&ids)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(file_ids)
}

/// Returns `true` when a directory rename/move would create a cycle or collide
/// with a sibling name (`models/knowledge.py:1089-1145`).
pub(crate) async fn directory_conflict(
    pool: &sqlx::PgPool,
    knowledge_id: Uuid,
    id: Uuid,
    new_parent: Option<Uuid>,
    new_name: &str,
) -> Result<bool, crate::error::ServerError> {
    let db_err = |e: sqlx::Error| crate::error::ServerError::Database(e.to_string());
    if let Some(parent) = new_parent {
        let cycle: bool = sqlx::query_scalar(
            "WITH RECURSIVE chain AS (SELECT id, parent_id FROM knowledge_directories WHERE id = $2 UNION SELECT d.id, d.parent_id FROM knowledge_directories d JOIN chain c ON d.id = c.parent_id WHERE c.parent_id IS NOT NULL) SELECT EXISTS (SELECT 1 FROM chain WHERE id = $1)",
        )
        .bind(id)
        .bind(parent)
        .fetch_one(pool)
        .await
        .map_err(db_err)?;
        if cycle {
            return Ok(true);
        }
    }
    let conflict: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM knowledge_directories WHERE knowledge_id = $1 AND parent_id IS NOT DISTINCT FROM $2 AND name = $3 AND id <> $4 LIMIT 1",
    )
    .bind(knowledge_id)
    .bind(new_parent)
    .bind(new_name)
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(db_err)?;
    Ok(conflict.is_some())
}
