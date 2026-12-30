//! Compaction domain logic (Wave 2): non-destructive shadow replacement.
#![allow(missing_docs, clippy::missing_errors_doc, clippy::too_many_arguments)]

use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{ChatStore, CompactionRecord, CompactionStore, MessageStore};

use super::meter::{derive_range, estimate_tokens};
use super::summarizer::Summarizer;

/// Non-destructive compaction domain service.
pub struct CompactionService {
    store: Arc<dyn CompactionStore>,
    messages: Arc<dyn MessageStore>,
    chats: Arc<dyn ChatStore>,
    summarizer: Summarizer,
}

impl CompactionService {
    #[must_use]
    pub fn new(
        store: Arc<dyn CompactionStore>,
        messages: Arc<dyn MessageStore>,
        chats: Arc<dyn ChatStore>,
        summarizer: Summarizer,
    ) -> Self {
        Self {
            store,
            messages,
            chats,
            summarizer,
        }
    }

    /// Run one manual compaction: read the session's messages, derive the
    /// shadowed range and token estimate, summarize via the configured model
    /// (or a deterministic fallback), and persist the record. The raw history
    /// is never deleted or rewritten (non-destructive invariant).
    pub async fn compact_now(
        &self,
        user_id: Uuid,
        session_id: Uuid,
    ) -> Result<CompactionRecord, ServerError> {
        self.ensure_owner(user_id, session_id).await?;
        let messages = self.messages.list_messages(session_id).await?;
        let range_start = derive_range(&messages);
        let token_count = estimate_tokens(&messages);
        let outcome = self.summarizer.summarize(user_id, &messages).await;
        let record = self
            .store
            .create(CompactionRecord {
                id: Uuid::now_v7(),
                session_id,
                range_start,
                summary: outcome.summary,
                model: outcome.model,
                token_count: Some(token_count),
                created_at: Utc::now(),
            })
            .await?;
        Ok(record)
    }

    /// Last committed summary for a session, or `None` when none has run.
    pub async fn last_summary(
        &self,
        user_id: Uuid,
        session_id: Uuid,
    ) -> Result<Option<CompactionRecord>, ServerError> {
        self.ensure_owner(user_id, session_id).await?;
        Ok(self.store.list(session_id).await?.into_iter().next())
    }

    async fn ensure_owner(&self, user_id: Uuid, session_id: Uuid) -> Result<(), ServerError> {
        let owned = self
            .chats
            .get_chat(session_id)
            .await?
            .is_some_and(|chat| chat.user_id == user_id);
        if owned {
            Ok(())
        } else {
            Err(ServerError::NotFound("session not found".into()))
        }
    }
}
