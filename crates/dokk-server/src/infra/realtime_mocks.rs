//! In-memory [`RealtimeHandle`] that records every broadcast for flow tests.
#![allow(missing_docs, clippy::doc_markdown)]

use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use serde_json::Value;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::realtime::{RealtimeHandle, SequenceAllocator};

/// Room a recorded emission targeted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendTarget {
    Chat {
        chat_id: String,
        skip_sid: Option<String>,
    },
    User(Uuid),
    Sid(String),
}

/// One recorded `RealtimeHandle` emission.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedSend {
    pub target: SendTarget,
    pub event: String,
    pub payload: Value,
}

/// Recording [`RealtimeHandle`] for other lanes' flow tests.
#[derive(Default)]
pub struct MockRealtimeHandle {
    sends: Mutex<Vec<RecordedSend>>,
    sequences: SequenceAllocator,
}

impl MockRealtimeHandle {
    /// Snapshot of every recorded emission, in order.
    #[must_use]
    pub fn sends(&self) -> Vec<RecordedSend> {
        self.lock().clone()
    }

    /// Drain the recorded emissions.
    #[must_use]
    pub fn take(&self) -> Vec<RecordedSend> {
        std::mem::take(&mut *self.lock())
    }

    /// Recorded emissions targeted at `chat:{chat_id}`.
    #[must_use]
    pub fn sends_to_chat(&self, chat_id: &str) -> Vec<RecordedSend> {
        self.lock()
            .iter()
            .filter(|send| matches!(&send.target, SendTarget::Chat { chat_id: id, .. } if id == chat_id))
            .cloned()
            .collect()
    }

    /// Recorded emissions targeted at `user:{user_id}`.
    #[must_use]
    pub fn sends_to_user(&self, user_id: Uuid) -> Vec<RecordedSend> {
        self.lock()
            .iter()
            .filter(|send| send.target == SendTarget::User(user_id))
            .cloned()
            .collect()
    }

    /// Drop all recorded emissions (sequence counters persist).
    pub fn clear(&self) {
        self.lock().clear();
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<RecordedSend>> {
        self.sends.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl RealtimeHandle for MockRealtimeHandle {
    async fn send_to_chat(
        &self,
        chat_id: &str,
        event: &str,
        payload: Value,
        skip_sid: Option<&str>,
    ) -> Result<(), ServerError> {
        self.lock().push(RecordedSend {
            target: SendTarget::Chat {
                chat_id: chat_id.to_string(),
                skip_sid: skip_sid.map(str::to_string),
            },
            event: event.to_string(),
            payload,
        });
        Ok(())
    }

    async fn send_to_user(
        &self,
        user_id: Uuid,
        event: &str,
        payload: Value,
    ) -> Result<(), ServerError> {
        self.lock().push(RecordedSend {
            target: SendTarget::User(user_id),
            event: event.to_string(),
            payload,
        });
        Ok(())
    }

    async fn send_to_sid(&self, sid: &str, event: &str, payload: Value) -> Result<(), ServerError> {
        self.lock().push(RecordedSend {
            target: SendTarget::Sid(sid.to_string()),
            event: event.to_string(),
            payload,
        });
        Ok(())
    }

    fn next_sequence(&self, chat_id: &str, message_id: &str) -> i64 {
        self.sequences.next(chat_id, message_id)
    }

    fn clear_sequence(&self, chat_id: &str, message_id: &str) {
        self.sequences.clear(chat_id, message_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn mock_records_sends_by_target() {
        let mock = MockRealtimeHandle::default();
        let user = Uuid::now_v7();
        mock.send_to_user(user, "events", json!({"a": 1}))
            .await
            .unwrap();
        mock.send_to_chat("chat-1", "events", json!({"b": 2}), Some("sid-1"))
            .await
            .unwrap();
        mock.send_to_sid("sid-2", "events", json!({"c": 3}))
            .await
            .unwrap();

        assert_eq!(mock.sends_to_user(user).len(), 1);
        let chat = mock.sends_to_chat("chat-1");
        assert_eq!(chat.len(), 1);
        assert_eq!(
            chat[0].target,
            SendTarget::Chat {
                chat_id: "chat-1".into(),
                skip_sid: Some("sid-1".into()),
            }
        );
        assert_eq!(mock.take().len(), 3);
        assert_eq!(mock.sends(), Vec::new());
    }

    #[tokio::test]
    async fn mock_sequences_match_allocator() {
        let mock = MockRealtimeHandle::default();
        assert_eq!(mock.next_sequence("c", "m"), 1);
        assert_eq!(mock.next_sequence("c", "m"), 2);
        mock.clear_sequence("c", "m");
        assert_eq!(mock.next_sequence("c", "m"), 1);
    }
}
