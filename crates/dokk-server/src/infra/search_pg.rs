//! Postgres adapter for [`SessionSearchStore`]: trigram-accelerated ILIKE over
//! `messages.content` (`ix_messages_content_trgm`, migration 0006).
#![allow(missing_docs)]
use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::search::{build_excerpt, content_text, kind_for_role, score_for_kind};
use crate::store::{SearchHit, SessionSearchStore};

#[derive(Debug, sqlx::FromRow)]
struct SearchRow {
    session_id: Uuid,
    title: Option<String>,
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
            .map_err(|e| ServerError::Database(e.to_string()))?;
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
}
