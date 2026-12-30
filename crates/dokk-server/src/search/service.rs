//! Session-search application logic: validation, scope/field filters, hybrid
//! lexical + semantic ranking, and live-table coverage (`complete`).
#![allow(missing_docs, clippy::missing_errors_doc, clippy::too_many_arguments)]

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::error::ServerError;
use crate::knowledge::embedder::{default_embedder, Embedder, DEFAULT_EMBED_MODEL};
use crate::store::{
    NewMessageEmbedding, SearchHit, SessionSearchStore, WorkspaceStore, EMBEDDING_DIM,
};

use super::rank::merge_ranked;
use super::types::{
    HighlightSpan, SearchMatch, SearchProgress, SearchProgressCounts, SearchQuery, SearchResult,
    SearchScope,
};

/// DSH default limit (`defaultLimit`).
pub const DEFAULT_LIMIT: i64 = 20;
/// DSH default maximum limit (`maxLimit`).
pub const MAX_LIMIT: i64 = 100;

/// Messages backfilled per search while the embedding index builds.
const INDEX_BATCH: i64 = 50;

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
    embedder: Arc<dyn Embedder>,
    workspaces: Option<Arc<dyn WorkspaceStore>>,
}

impl SearchService {
    #[must_use]
    pub fn new(store: Arc<dyn SessionSearchStore>) -> Self {
        Self {
            store,
            embedder: default_embedder(),
            workspaces: None,
        }
    }

    #[must_use]
    pub fn with_embedder(store: Arc<dyn SessionSearchStore>, embedder: Arc<dyn Embedder>) -> Self {
        Self {
            store,
            embedder,
            workspaces: None,
        }
    }

    /// Attach the workspace store that resolves `workspaces` scope to the
    /// sessions accounted to the caller's workspaces.
    #[must_use]
    pub fn with_workspaces(mut self, workspaces: Arc<dyn WorkspaceStore>) -> Self {
        self.workspaces = Some(workspaces);
        self
    }

    /// Run a hybrid session search over the live message table plus the
    /// embedding index.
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
        let fields = Self::resolve_fields(query.fields.as_deref())?;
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
        let workspace_filter = match &scope {
            SearchScope::Workspaces { .. } => match self.workspace_sessions(user_id, &scope).await?
            {
                Some(allowed) if !allowed.is_empty() => Some(allowed),
                _ => return Ok(empty_result()),
            },
            _ => None,
        };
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
        let filtered =
            session_filter.is_some() || kind_filter.is_some() || workspace_filter.is_some();
        let fetch_limit = if filtered { MAX_LIMIT + 1 } else { limit + 1 };

        let mut lexical = self.store.search(user_id, q, fetch_limit).await?;

        // Semantic retrieval is additive and best-effort; field-filtered
        // searches stay purely lexical (a field list never admits `semantic`).
        let mut semantic = Vec::new();
        if kind_filter.is_none() {
            semantic = self.semantic_hits(user_id, q, fetch_limit).await;
        }
        if let Some(session_id) = session_filter {
            lexical.retain(|hit| hit.session_id == session_id);
            semantic.retain(|hit| hit.session_id == session_id);
        }
        if let Some(kinds) = kind_filter.as_ref() {
            lexical.retain(|hit| kinds.contains(&hit.kind.as_str()));
        }
        if let Some(allowed) = workspace_filter.as_ref() {
            lexical.retain(|hit| allowed.contains(&hit.session_id));
            semantic.retain(|hit| allowed.contains(&hit.session_id));
        }
        let limit_usize = usize::try_from(limit).unwrap_or(usize::MAX);
        let (hits, has_more) = merge_ranked(lexical, semantic, limit_usize);

        let (complete, progress) = if kind_filter.is_some() {
            (true, None)
        } else {
            self.coverage(user_id).await
        };
        Ok(SearchResult {
            matches: hits.into_iter().map(|hit| to_match(hit, q)).collect(),
            has_more,
            complete,
            progress,
        })
    }

    fn resolve_fields(fields: Option<&[String]>) -> Result<Option<BTreeSet<&str>>, ServerError> {
        match fields {
            None => Ok(None),
            Some([]) => Err(ServerError::InvalidRequest(
                "fields must not be empty".to_string(),
            )),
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
                Ok(Some(set))
            }
        }
    }

    /// Sessions accounted to the caller-owned workspaces in a `workspaces`
    /// scope. `None` when no workspace store is wired (treated as empty).
    async fn workspace_sessions(
        &self,
        user_id: uuid::Uuid,
        scope: &SearchScope,
    ) -> Result<Option<BTreeSet<uuid::Uuid>>, ServerError> {
        let SearchScope::Workspaces {
            workspace_ids: Some(ids),
        } = scope
        else {
            return Ok(None);
        };
        let Some(workspaces) = self.workspaces.as_ref() else {
            return Ok(None);
        };
        let mut allowed = BTreeSet::new();
        for id in ids {
            if workspaces.get(*id, user_id).await?.is_some() {
                allowed.extend(workspaces.list_session_ids(*id).await?);
            }
        }
        Ok(Some(allowed))
    }

    /// Backfill the embedding index, then return semantic hits; never fails.
    async fn semantic_hits(&self, user_id: uuid::Uuid, q: &str, limit: i64) -> Vec<SearchHit> {
        let Some(embedding) = self.embed_query(q).await else {
            return Vec::new();
        };
        self.backfill(user_id).await;
        self.store
            .search_semantic(user_id, &embedding, limit)
            .await
            .unwrap_or_default()
    }

    async fn embed_query(&self, q: &str) -> Option<Vec<f32>> {
        let embedding = self
            .embedder
            .embed(&[q.to_string()])
            .await
            .ok()?
            .into_iter()
            .next()?;
        (embedding.len() == EMBEDDING_DIM).then_some(embedding)
    }

    async fn backfill(&self, user_id: uuid::Uuid) {
        let Ok(pending) = self.store.unembedded_messages(user_id, INDEX_BATCH).await else {
            return;
        };
        if pending.is_empty() {
            return;
        }
        let texts: Vec<String> = pending.iter().map(|m| m.content.clone()).collect();
        let Ok(embeddings) = self.embedder.embed(&texts).await else {
            return;
        };
        if embeddings.len() != texts.len() {
            return;
        }
        let mut rows = Vec::with_capacity(pending.len());
        for (message, embedding) in pending.into_iter().zip(embeddings) {
            if embedding.len() != EMBEDDING_DIM {
                continue;
            }
            rows.push(NewMessageEmbedding {
                message_id: message.message_id,
                chat_id: message.chat_id,
                user_id: message.user_id,
                kind: message.kind,
                content: message.content,
                model: DEFAULT_EMBED_MODEL.to_string(),
                embedding,
            });
        }
        if !rows.is_empty() {
            let _ = self.store.index_embeddings(rows).await;
        }
    }

    async fn coverage(&self, user_id: uuid::Uuid) -> (bool, Option<SearchProgress>) {
        let (indexed, total) = self
            .store
            .embedding_coverage(user_id)
            .await
            .unwrap_or((0, 0));
        let complete = indexed >= total;
        let progress = if complete {
            None
        } else {
            Some(SearchProgress {
                state: "indexing".to_string(),
                counts: Some(SearchProgressCounts { indexed, total }),
            })
        };
        (complete, progress)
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
