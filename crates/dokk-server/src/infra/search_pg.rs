//! Postgres adapter for [`SessionSearchStore`]: trigram-accelerated ILIKE over
//! `messages.content` (`ix_messages_content_trgm`, migration 0006) plus pgvector
//! semantic retrieval over `message_embeddings` (migration 0008).
#![allow(missing_docs)]
use async_trait::async_trait;
use pgvector::Vector;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::search::{
    build_excerpt, content_text, kind_for_role, score_for_kind, SEMANTIC_KIND,
};
use crate::store::{
    MessageToEmbed, NewMessageEmbedding, SearchHit, SessionSearchStore, EMBEDDING_DIM,
};

#[derive(Debug, sqlx::FromRow)]
struct SearchRow {
    session_id: Uuid,
    title: Option<String>,
    role: String,
    content: String,
}

#[derive(Debug, sqlx::FromRow)]
struct SemanticRow {
    session_id: Uuid,
    title: Option<String>,
    content: String,
    score: f64,
}

#[derive(Debug, sqlx::FromRow)]
struct UnembeddedRow {
    message_id: Uuid,
    chat_id: Uuid,
    user_id: Uuid,
    role: String,
    content: String,
}

#[derive(Clone)]
pub struct PgSessionSearchStore {
    pool: PgPool,
}

impl PgSessionSearchStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn db_err(e: &sqlx::Error) -> ServerError {
    ServerError::Database(e.to_string())
}

/// Escape LIKE wildcards so the query is a literal substring match.
fn escape_like(query: &str) -> String {
    let mut escaped = String::with_capacity(query.len());
    for ch in query.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}

// `content::text` is the indexed expression; `DISTINCT ON` keeps the newest
// matching message per session, then sessions order newest-chat-first.
const SEARCH_SQL: &str = r"
    SELECT session_id, title, role, content
    FROM (
        SELECT DISTINCT ON (m.chat_id)
            m.chat_id AS session_id,
            c.title AS title,
            m.role AS role,
            m.content::text AS content,
            c.updated_at AS updated_at,
            m.created_at AS created_at,
            m.id AS id
        FROM messages m
        JOIN chats c ON c.id = m.chat_id
        WHERE c.user_id = $1
          AND m.content::text ILIKE '%' || $2 || '%'
        ORDER BY m.chat_id, c.updated_at DESC, m.created_at DESC, m.id DESC
    ) hits
    ORDER BY updated_at DESC, session_id ASC
            LIMIT $3
";

// Nearest embedding per session, then sessions order highest score first.
const SEMANTIC_SQL: &str = r"
    SELECT session_id, title, content, score
    FROM (
        SELECT DISTINCT ON (e.chat_id)
            e.chat_id AS session_id,
            c.title AS title,
            e.content AS content,
            (2.0 - (e.embedding <=> $2)::float8) / 2.0 AS score
        FROM message_embeddings e
        JOIN chats c ON c.id = e.chat_id
        WHERE e.user_id = $1
        ORDER BY e.chat_id, e.embedding <=> $2, e.message_id ASC
    ) hits
    ORDER BY score DESC, session_id ASC
            LIMIT $3
";

const UNEMBEDDED_SQL: &str = r"
    SELECT m.id AS message_id, m.chat_id, c.user_id AS user_id, m.role AS role, m.content::text AS content
    FROM messages m
    JOIN chats c ON c.id = m.chat_id
    WHERE c.user_id = $1
      AND m.content IS NOT NULL
      AND NOT EXISTS (SELECT 1 FROM message_embeddings e WHERE e.message_id = m.id)
    ORDER BY m.created_at DESC, m.id DESC
    LIMIT $2
";

#[async_trait]
impl SessionSearchStore for PgSessionSearchStore {
    async fn search(
        &self,
        user_id: Uuid,
        query: &str,
        limit: i64,
    ) -> Result<Vec<SearchHit>, ServerError> {
        let query = query.trim();
        if query.is_empty() || limit <= 0 {
            return Ok(Vec::new());
        }
        let rows = sqlx::query_as::<_, SearchRow>(SEARCH_SQL)
            .bind(user_id)
            .bind(escape_like(query))
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| db_err(&e))?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let kind = kind_for_role(&row.role);
                let text = content_text(&row.content);
                SearchHit {
                    session_id: row.session_id,
                    title: row.title,
                    excerpt: build_excerpt(&text, query),
                    kind: kind.to_string(),
                    score: score_for_kind(kind),
                }
            })
            .collect())
    }

    async fn search_semantic(
        &self,
        user_id: Uuid,
        query_embedding: &[f32],
        limit: i64,
    ) -> Result<Vec<SearchHit>, ServerError> {
        if query_embedding.len() != EMBEDDING_DIM || limit <= 0 {
            return Ok(Vec::new());
        }
        let vector = Vector::from(query_embedding.to_vec());
        let rows = sqlx::query_as::<_, SemanticRow>(SEMANTIC_SQL)
            .bind(user_id)
            .bind(&vector)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| db_err(&e))?;
        Ok(rows
            .into_iter()
            .map(|row| SearchHit {
                session_id: row.session_id,
                title: row.title,
                excerpt: build_excerpt(&row.content, ""),
                kind: SEMANTIC_KIND.to_string(),
                score: row.score,
            })
            .collect())
    }

    async fn unembedded_messages(
        &self,
        user_id: Uuid,
        limit: i64,
    ) -> Result<Vec<MessageToEmbed>, ServerError> {
        if limit <= 0 {
            return Ok(Vec::new());
        }
        let rows = sqlx::query_as::<_, UnembeddedRow>(UNEMBEDDED_SQL)
            .bind(user_id)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| db_err(&e))?;
        Ok(rows
            .into_iter()
            .map(|row| {
                let kind = kind_for_role(&row.role);
                MessageToEmbed {
                    message_id: row.message_id,
                    chat_id: row.chat_id,
                    user_id: row.user_id,
                    kind: kind.to_string(),
                    content: content_text(&row.content),
                }
            })
            .collect())
    }

    async fn index_embeddings(&self, rows: Vec<NewMessageEmbedding>) -> Result<u64, ServerError> {
        let mut total = 0_u64;
        let mut tx = self.pool.begin().await.map_err(|e| db_err(&e))?;
        for row in rows {
            if row.embedding.len() != EMBEDDING_DIM {
                continue;
            }
            let vector = Vector::from(row.embedding);
            let res = sqlx::query(
                "INSERT INTO message_embeddings (message_id, chat_id, user_id, kind, content, model, embedding) VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (message_id) DO NOTHING",
            )
            .bind(row.message_id)
            .bind(row.chat_id)
            .bind(row.user_id)
            .bind(&row.kind)
            .bind(&row.content)
            .bind(&row.model)
            .bind(&vector)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(&e))?;
            total += res.rows_affected();
        }
        tx.commit().await.map_err(|e| db_err(&e))?;
        Ok(total)
    }

    async fn embedding_coverage(&self, user_id: Uuid) -> Result<(i64, i64), ServerError> {
        let indexed: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM message_embeddings WHERE user_id = $1")
                .bind(user_id)
                .fetch_one(&self.pool)
                .await
                .map_err(|e| db_err(&e))?;
        let total: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM messages m JOIN chats c ON c.id = m.chat_id WHERE c.user_id = $1 AND m.content IS NOT NULL",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| db_err(&e))?;
        Ok((indexed, total))
    }
}
