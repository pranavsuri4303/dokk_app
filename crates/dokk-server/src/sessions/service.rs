//! Session event-log read service: ownership-checked cursor reads over the
//! append-only `session_events` log.
#![allow(missing_docs, clippy::missing_errors_doc)]

use std::sync::Arc;

use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{ChatStore, EventLogStore};

use super::types::{event_view, SessionEventsView};

/// Read-side application service for sessions (a session is a chat id).
#[derive(Clone)]
pub struct SessionEventsService {
    chats: Arc<dyn ChatStore>,
    events: Arc<dyn EventLogStore>,
}

impl SessionEventsService {
    #[must_use]
    pub fn new(chats: Arc<dyn ChatStore>, events: Arc<dyn EventLogStore>) -> Self {
        Self { chats, events }
    }

    /// Return the session's events with `seq > after_seq` in ascending order,
    /// or a 404 when the session is unknown or belongs to another user.
    pub async fn list(
        &self,
        user_id: Uuid,
        session_id: Uuid,
        after_seq: Option<i64>,
    ) -> Result<SessionEventsView, ServerError> {
        if after_seq.is_some_and(|seq| seq < 0) {
            return Err(ServerError::InvalidRequest(
                "after_seq must not be negative".to_string(),
            ));
        }
        let chat = self.chats.get_chat(session_id).await?;
        match chat {
            Some(chat) if chat.user_id == user_id => {}
            _ => return Err(ServerError::NotFound("session not found".to_string())),
        }
        let records = self.events.list_events(session_id, after_seq).await?;
        let next_seq = records.last().map(|event| event.seq).or(after_seq);
        Ok(SessionEventsView {
            events: records.iter().map(event_view).collect(),
            next_seq,
        })
    }
}
