//! Session-search port (Wave 2).
//!
//! x-dokk-note: v1 `SessionSearchStore::search` is lexical only — a
//! trigram-accelerated ILIKE over `messages.content` (`ix_messages_content_trgm`).
//! Semantic pgvector retrieval over knowledge chunks is a later lane; hits
//! therefore never carry `kind: "semantic"`.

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
    /// Matched field kind (`prompt` | `response` | `tool-result` in v1).
    pub kind: String,
    pub score: f64,
}

/// Server-side session search over stored message content.
#[async_trait]
pub trait SessionSearchStore: Send + Sync {
    /// Best-first hits, one per session, at most `limit`.
    async fn search(
        &self,
        user_id: Uuid,
        query: &str,
        limit: i64,
    ) -> Result<Vec<SearchHit>, ServerError>;
}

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
