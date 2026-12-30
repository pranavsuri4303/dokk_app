//! Session-search application logic: validation, scope/field filters, result
//! truncation (`has_more`), and live-table coverage (`complete`).
#![allow(missing_docs, clippy::missing_errors_doc, clippy::too_many_arguments)]

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::error::ServerError;
use crate::store::{SearchHit, SessionSearchStore};

use super::types::{HighlightSpan, SearchMatch, SearchQuery, SearchResult, SearchScope};

/// DSH default limit (`defaultLimit`).
pub const DEFAULT_LIMIT: i64 = 20;
/// DSH default maximum limit (`maxLimit`).
pub const MAX_LIMIT: i64 = 100;

/// Contract fields accepted in `fields` (a bad name is a 400, not a 422).
const CONTRACT_FIELDS: [&str; 6] = [
    "title",
    "prompt",
    "response",
    "thinking",
    "tool-call",
    "tool-result",
];
/// Fields the lexical v1 index can actually produce.
const INDEXED_FIELDS: [&str; 3] = ["prompt", "response", "tool-result"];

pub struct SearchService {
    store: Arc<dyn SessionSearchStore>,
}

impl SearchService {
    #[must_use]
    pub fn new(store: Arc<dyn SessionSearchStore>) -> Self {
        Self { store }
    }

    /// Run a session search over the live message table.
    ///
    /// # Errors
    ///
    /// Returns [`ServerError::InvalidRequest`] for a blank/NUL query, an
    /// out-of-range `limit`, an empty or unknown `fields` list, or a scope
    /// missing its required id. Store failures propagate unchanged.
    pub async fn search(
        &self,
        user_id: uuid::Uuid,
        query: SearchQuery,
    ) -> Result<SearchResult, ServerError> {
        let q = query.q.trim();
        if q.is_empty() {
            return Err(ServerError::InvalidRequest(
                "q must not be empty".to_string(),
            ));
        }
        if q.contains('\0') {
            return Err(ServerError::InvalidRequest(
                "q must not contain NUL".to_string(),
            ));
        }
        let limit = query.limit.unwrap_or(DEFAULT_LIMIT);
        if !(1..=MAX_LIMIT).contains(&limit) {
            return Err(ServerError::InvalidRequest(format!(
                "limit must be between 1 and {MAX_LIMIT}"
            )));
        }
        let fields = match query.fields.as_deref() {
            None => None,
            Some([]) => {
                return Err(ServerError::InvalidRequest(
                    "fields must not be empty".to_string(),
                ))
            }
            Some(list) => {
                let mut set = BTreeSet::new();
                for field in list {
                    if !CONTRACT_FIELDS.contains(&field.as_str()) {
                        return Err(ServerError::InvalidRequest(format!(
                            "invalid field: {field}"
                        )));
                    }
                    set.insert(field.as_str());
                }
                Some(set)
            }
        };
        let scope = query.scope.unwrap_or(SearchScope::Global);
        let session_filter = match &scope {
            SearchScope::Session { session_id: None } => {
                return Err(ServerError::InvalidRequest(
                    "scope.sessionId is required when scope.kind is session".to_string(),
                ))
            }
            SearchScope::Session { session_id } => *session_id,
            SearchScope::Workspaces {
                workspace_ids: None,
            } => {
                return Err(ServerError::InvalidRequest(
                    "scope.workspaceIds is required when scope.kind is workspaces".to_string(),
                ))
            }
            SearchScope::Workspaces { .. } | SearchScope::Global => None,
        };
        // No session↔workspace association exists yet, so none is in scope.
        if matches!(&scope, SearchScope::Workspaces { .. }) {
            return Ok(empty_result());
        }
        let kind_filter: Option<Vec<&str>> = fields.as_ref().map(|set| {
            set.iter()
                .copied()
                .filter(|field| INDEXED_FIELDS.contains(field))
                .collect()
        });
        if kind_filter.as_ref().is_some_and(Vec::is_empty) {
            return Ok(empty_result());
        }
        // Over-fetch only when post-filters can drop hits, so the page is full.
        let filtered = session_filter.is_some() || kind_filter.is_some();
        let fetch_limit = if filtered { MAX_LIMIT + 1 } else { limit + 1 };
        let mut hits = self.store.search(user_id, q, fetch_limit).await?;
        if let Some(session_id) = session_filter {
            hits.retain(|hit| hit.session_id == session_id);
        }
        if let Some(kinds) = kind_filter.as_ref() {
            hits.retain(|hit| kinds.contains(&hit.kind.as_str()));
        }
        let limit_usize = usize::try_from(limit).unwrap_or(usize::MAX);
        let has_more = hits.len() > limit_usize;
        hits.truncate(limit_usize);
        Ok(SearchResult {
            matches: hits.into_iter().map(|hit| to_match(hit, q)).collect(),
            has_more,
            complete: true,
            progress: None,
        })
    }
}

fn empty_result() -> SearchResult {
    SearchResult {
        matches: Vec::new(),
        has_more: false,
        complete: true,
        progress: None,
    }
}

fn to_match(hit: SearchHit, query: &str) -> SearchMatch {
    let highlights = highlight_spans(&hit.excerpt, query);
    SearchMatch {
        session_id: hit.session_id,
        title: hit.title,
        excerpt: hit.excerpt,
        highlights,
        score: hit.score,
        kind: hit.kind,
    }
}

/// Non-overlapping, ascending occurrences of `query` in `excerpt` as UTF-16
/// code-unit offsets.
#[must_use]
pub fn highlight_spans(excerpt: &str, query: &str) -> Vec<HighlightSpan> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let hay = excerpt.to_lowercase();
    let char_count = excerpt.chars().count();
    let mut spans = Vec::new();
    let mut from = 0;
    while let Some(offset) = hay[from..].find(&needle) {
        let start_byte = from + offset;
        let end_byte = start_byte + needle.len();
        let start_char = hay[..start_byte].chars().count();
        let end_char = hay[..end_byte].chars().count().min(char_count);
        let start = utf16_offset(excerpt, start_char);
        let end = utf16_offset(excerpt, end_char);
        if end > start {
            spans.push(HighlightSpan { start, end });
        }
        from = end_byte;
    }
    spans
}

fn utf16_offset(text: &str, char_index: usize) -> usize {
    text.chars().take(char_index).map(char::len_utf16).sum()
}
