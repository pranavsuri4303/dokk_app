//! In-memory [`SessionSearchStore`] for unit and flow tests.
#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::search::rank::semantic_score;
use crate::store::search::{build_excerpt, kind_for_role, score_for_kind, SEMANTIC_KIND};
use crate::store::{MessageToEmbed, NewMessageEmbedding, SearchHit, SessionSearchStore};

/// One in-memory message searched by [`MockSessionSearchStore`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MockSearchMessage {
    pub user_id: Uuid,
    pub session_id: Uuid,
    pub title: Option<String>,
    pub role: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

/// One pre-loaded semantic embedding matched by [`MockSessionSearchStore`].
#[derive(Debug, Clone, PartialEq)]
pub struct MockSearchEmbedding {
    pub user_id: Uuid,
    pub session_id: Uuid,
    pub title: Option<String>,
    pub content: String,
    pub embedding: Vec<f32>,
}

impl MockSearchMessage {
    #[must_use]
    pub fn new(
        session_id: Uuid,
        title: Option<&str>,
        role: &str,
        content: &str,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            user_id: Uuid::nil(),
            session_id,
            title: title.map(str::to_string),
            role: role.to_string(),
            content: content.to_string(),
            created_at,
        }
    }

    #[must_use]
    pub fn for_user(mut self, user_id: Uuid) -> Self {
        self.user_id = user_id;
        self
    }
}

#[derive(Debug, Default)]
pub struct MockSessionSearchStore {
    messages: Mutex<Vec<MockSearchMessage>>,
    embeddings: Mutex<Vec<MockSearchEmbedding>>,
}

impl MockSessionSearchStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_messages(messages: Vec<MockSearchMessage>) -> Self {
        Self {
            messages: Mutex::new(messages),
            embeddings: Mutex::new(Vec::new()),
        }
    }

    /// Append a message to the in-memory list.
    ///
    /// # Panics
    ///
    /// # Panics
    /// Panics if the internal mutex is poisoned.
    pub fn insert(&self, message: MockSearchMessage) {
        self.messages.lock().unwrap().push(message);
    }

    /// Pre-load a semantic embedding for semantic retrieval.
    ///
    /// # Panics
    /// Panics if the internal mutex is poisoned.
    pub fn insert_embedding(&self, embedding: MockSearchEmbedding) {
        self.embeddings.lock().unwrap().push(embedding);
    }
}

#[async_trait]
impl SessionSearchStore for MockSessionSearchStore {
    async fn search(
        &self,
        user_id: Uuid,
        query: &str,
        limit: i64,
    ) -> Result<Vec<SearchHit>, ServerError> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() || limit <= 0 {
            return Ok(Vec::new());
        }
        let messages = self.messages.lock().unwrap();
        let mut best: HashMap<Uuid, (SearchHit, DateTime<Utc>)> = HashMap::new();
        for message in messages
            .iter()
            .filter(|m| m.user_id == user_id && m.content.to_lowercase().contains(&needle))
        {
            let kind = kind_for_role(&message.role);
            let candidate = (
                SearchHit {
                    session_id: message.session_id,
                    title: message.title.clone(),
                    excerpt: build_excerpt(&message.content, &needle),
                    kind: kind.to_string(),
                    score: score_for_kind(kind),
                },
                message.created_at,
            );
            let replace = match best.get(&message.session_id) {
                None => true,
                Some((existing, existing_at)) => candidate
                    .0
                    .score
                    .total_cmp(&existing.score)
                    .then_with(|| candidate.1.cmp(existing_at))
                    .is_gt(),
            };
            if replace {
                best.insert(message.session_id, candidate);
            }
        }
        let mut hits: Vec<(SearchHit, DateTime<Utc>)> = best.into_values().collect();
        hits.sort_by(|a, b| {
            b.0.score
                .total_cmp(&a.0.score)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.0.session_id.cmp(&b.0.session_id))
        });
        let take = usize::try_from(limit).unwrap_or(usize::MAX);
        Ok(hits.into_iter().take(take).map(|(hit, _)| hit).collect())
    }

    async fn search_semantic(
        &self,
        user_id: Uuid,
        query_embedding: &[f32],
        limit: i64,
    ) -> Result<Vec<SearchHit>, ServerError> {
        if query_embedding.is_empty() || limit <= 0 {
            return Ok(Vec::new());
        }
        let embeddings = self.embeddings.lock().unwrap();
        let mut best: HashMap<Uuid, SearchHit> = HashMap::new();
        for e in embeddings.iter().filter(|e| e.user_id == user_id) {
            let candidate = SearchHit {
                session_id: e.session_id,
                title: e.title.clone(),
                excerpt: build_excerpt(&e.content, ""),
                kind: SEMANTIC_KIND.to_string(),
                score: semantic_score(query_embedding, &e.embedding),
            };
            let replace = match best.get(&e.session_id) {
                None => true,
                Some(existing) => candidate.score > existing.score,
            };
            if replace {
                best.insert(e.session_id, candidate);
            }
        }
        let mut hits: Vec<SearchHit> = best.into_values().collect();
        hits.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.session_id.cmp(&b.session_id))
        });
        let take = usize::try_from(limit).unwrap_or(usize::MAX);
        Ok(hits.into_iter().take(take).collect())
    }

    async fn unembedded_messages(
        &self,
        _user_id: Uuid,
        _limit: i64,
    ) -> Result<Vec<MessageToEmbed>, ServerError> {
        Ok(Vec::new())
    }

    async fn index_embeddings(&self, _rows: Vec<NewMessageEmbedding>) -> Result<u64, ServerError> {
        Ok(0)
    }

    async fn embedding_coverage(&self, _user_id: Uuid) -> Result<(i64, i64), ServerError> {
        Ok((0, 0))
    }
}
