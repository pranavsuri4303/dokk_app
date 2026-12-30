//! Compaction domain logic (Wave 2): non-destructive shadow replacement.
//! This first cut reads the session's raw messages, writes a deterministic
//! placeholder summary, and persists a [`CompactionRecord`]. The real
//! model-summarizer and the loop's shadow-replacement history derivation are
//! LATER lanes.
#![allow(missing_docs, clippy::missing_errors_doc, clippy::too_many_arguments)]

use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{ChatStore, CompactionRecord, CompactionStore, MessageStore};

/// Non-destructive compaction domain service.
pub struct CompactionService {
    store: Arc<dyn CompactionStore>,
    messages: Arc<dyn MessageStore>,
    chats: Arc<dyn ChatStore>,
}

impl CompactionService {
    #[must_use]
    pub fn new(
        store: Arc<dyn CompactionStore>,
        messages: Arc<dyn MessageStore>,
        chats: Arc<dyn ChatStore>,
    ) -> Self {
        Self {
            store,
            messages,
            chats,
        }
    }

    /// Run one manual compaction: read the session's messages, write a
    /// deterministic placeholder summary, and persist the record. The raw
    /// history is never deleted or rewritten (non-destructive invariant).
    pub async fn compact_now(
        &self,
        user_id: Uuid,
        session_id: Uuid,
    ) -> Result<CompactionRecord, ServerError> {
        self.ensure_owner(user_id, session_id).await?;
        let messages = self.messages.list_messages(session_id).await?;
        let summary = placeholder_summary(messages.len());
        let record = self
            .store
            .create(CompactionRecord {
                id: Uuid::now_v7(),
                session_id,
                range_start: None,
                summary,
                model: None,
                // Placeholder: raw message count stands in for shadowed tokens
                // until the summarizer lane computes a real estimate.
                token_count: Some(i32::try_from(messages.len()).unwrap_or(i32::MAX)),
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

/// Deterministic placeholder summary. Replaced by the auxiliary summarizer
/// model in a later lane; the range derivation also lands later.
fn placeholder_summary(message_count: usize) -> String {
    format!(
        "Non-destructive compaction placeholder: {message_count} raw message(s) remain in the append-only session log and are shadowed by this checkpoint. The model summarizer and range derivation land in later lanes."
    )
}
