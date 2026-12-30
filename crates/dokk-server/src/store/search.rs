//! Session-search port (Wave 2): lexical full-text plus pgvector semantic.
//!
//! x-dokk-note: `search` is lexical (trigram-accelerated ILIKE over
//! `messages.content`); `search_semantic` retrieves nearest `message_embeddings`
//! rows for an embedded query. Semantic hits carry `kind: "semantic"`.

#![allow(missing_docs, clippy::missing_errors_doc)]

use async_trait::async_trait;
use uuid::Uuid;

use crate::error::ServerError;

/// One ranked session hit with its representative excerpt.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub session_id: Uuid,
    pub title: Option<String>,
    pub excerpt: String,
    /// Matched field kind (`prompt` | `response` | `tool-result` | `semantic`).
    pub kind: String,
    pub score: f64,
}

/// A stored message that still needs an embedding (backfill input).
#[derive(Debug, Clone, PartialEq)]
pub struct MessageToEmbed {
    pub message_id: Uuid,
    pub chat_id: Uuid,
    pub user_id: Uuid,
    pub kind: String,
    pub content: String,
}

/// An embedded-message row to persist (backfill output).
#[derive(Debug, Clone, PartialEq)]
pub struct NewMessageEmbedding {
    pub message_id: Uuid,
    pub chat_id: Uuid,
    pub user_id: Uuid,
    pub kind: String,
    pub content: String,
    pub model: String,
    pub embedding: Vec<f32>,
}

/// Server-side session search over stored message content.
#[async_trait]
pub trait SessionSearchStore: Send + Sync {
    /// Best-first lexical hits, one per session, at most `limit`.
    async fn search(
        &self,
        user_id: Uuid,
        query: &str,
        limit: i64,
    ) -> Result<Vec<SearchHit>, ServerError>;

    /// Nearest embedded messages for `query_embedding` (`EMBEDDING_DIM` dims),
    /// one hit per session, highest cosine score first, all `kind: "semantic"`.
    async fn search_semantic(
        &self,
        user_id: Uuid,
        query_embedding: &[f32],
        limit: i64,
    ) -> Result<Vec<SearchHit>, ServerError>;

    /// Newest messages without an embedding, at most `limit`.
    async fn unembedded_messages(
        &self,
        user_id: Uuid,
        limit: i64,
    ) -> Result<Vec<MessageToEmbed>, ServerError>;

    /// Persist embeddings idempotently (skip already-embedded message ids).
    async fn index_embeddings(&self, rows: Vec<NewMessageEmbedding>) -> Result<u64, ServerError>;

    /// `(indexed, total)` embedding coverage for a user.
    async fn embedding_coverage(&self, user_id: Uuid) -> Result<(i64, i64), ServerError>;
}

/// `kind` carried by pgvector semantic hits.
pub(crate) const SEMANTIC_KIND: &str = "semantic";

/// DSH default excerpt bound: 160 Unicode code points.
pub(crate) const EXCERPT_CHARS: usize = 160;

/// DSH per-field weights (`session-search-sqlite` weights).
#[must_use]
pub(crate) fn score_for_kind(kind: &str) -> f64 {
    match kind {
        "title" => 4.0,
        "prompt" => 3.0,
        "response" => 2.0,
        "tool-call" => 1.5,
        "tool-result" => 0.5,
        // `thinking` and unknown kinds weigh 1.0.
        _ => 1.0,
    }
}

/// Map a stored message role to its contract field kind.
#[must_use]
pub(crate) fn kind_for_role(role: &str) -> &'static str {
    match role {
        "user" => "prompt",
        "tool" => "tool-result",
        _ => "response",
    }
}

/// Plain text of a `messages.content` JSONB value (string or block list).
#[must_use]
pub(crate) fn content_text(raw: &str) -> String {
    match serde_json::from_str::<serde_json::Value>(raw) {
        Ok(serde_json::Value::String(text)) => text,
        Ok(serde_json::Value::Array(blocks)) => blocks
            .iter()
            .filter_map(block_text)
            .collect::<Vec<_>>()
            .join(" "),
        Ok(serde_json::Value::Object(obj)) => {
            match obj.get("text").and_then(serde_json::Value::as_str) {
                Some(text) => text.to_string(),
                None => raw.to_string(),
            }
        }
        _ => raw.to_string(),
    }
}

fn block_text(block: &serde_json::Value) -> Option<&str> {
    block.as_str().or_else(|| {
        block
            .get("text")
            .or_else(|| block.get("content"))
            .and_then(serde_json::Value::as_str)
    })
}

/// Bounded plain-text excerpt centered on the match (≤ [`EXCERPT_CHARS`]).
#[must_use]
pub(crate) fn build_excerpt(text: &str, query: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars: Vec<char> = flat.chars().collect();
    if chars.len() <= EXCERPT_CHARS {
        return flat;
    }
    let match_char = find_char_index(&flat, query).unwrap_or(0);
    let mut start = match_char.saturating_sub(48);
    if start + EXCERPT_CHARS > chars.len() {
        start = chars.len() - EXCERPT_CHARS;
    }
    let mut end = start + EXCERPT_CHARS;
    let prefix = start > 0;
    let suffix = end < chars.len();
    end -= usize::from(prefix) + usize::from(suffix);
    let mut out = String::with_capacity(EXCERPT_CHARS * 2);
    if prefix {
        out.push('…');
    }
    out.extend(&chars[start..end]);
    if suffix {
        out.push('…');
    }
    out
}

fn find_char_index(haystack: &str, needle: &str) -> Option<usize> {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() {
        return None;
    }
    let hay = haystack.to_lowercase();
    hay.find(&needle).map(|byte| hay[..byte].chars().count())
}
