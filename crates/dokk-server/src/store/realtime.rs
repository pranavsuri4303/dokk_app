//! Realtime broadcast port (`RealtimeHandle`) + per-message sequence allocator.
#![allow(missing_docs)]

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use serde_json::Value;
use uuid::Uuid;

use crate::error::ServerError;

pub use dokk_domain::realtime::EVENTS_EVENT_NAME;

/// Outbound broadcast port for server lanes (completions, chats, ...).
///
/// Room-oriented like the vendor's `sio.emit(event, payload, room=...)`
/// (`socket/main.py:1902-1958`): `send_to_user` targets `user:{id}`,
/// `send_to_chat` targets `chat:{id}` with an optional `skip_sid`, and
/// `send_to_sid` targets one socket. Implemented by the `socketioxide`
/// adapter (`crate::realtime::SocketIoRealtime`) and by `MockRealtimeHandle`.
#[async_trait]
pub trait RealtimeHandle: Send + Sync {
    /// Emit `event` with `payload` to the shared room `chat:{chat_id}`,
    /// excluding `skip_sid` (the requesting socket) when given.
    async fn send_to_chat(
        &self,
        chat_id: &str,
        event: &str,
        payload: Value,
        skip_sid: Option<&str>,
    ) -> Result<(), ServerError>;

    /// Emit `event` with `payload` to the user's private room `user:{user_id}`.
    async fn send_to_user(
        &self,
        user_id: Uuid,
        event: &str,
        payload: Value,
    ) -> Result<(), ServerError>;

    /// Emit `event` with `payload` to a single socket (`to=sid`, e.g. `access:updated`).
    async fn send_to_sid(&self, sid: &str, event: &str, payload: Value) -> Result<(), ServerError>;

    /// Next per-`(chat_id, message_id)` sequence number, starting at 1
    /// (vendor `stream_sequence`, `middleware.py:5175,5192,5390`).
    fn next_sequence(&self, chat_id: &str, message_id: &str) -> i64;

    /// Forget the message's sequence baseline (`done:true` / approval-pause reset).
    fn clear_sequence(&self, chat_id: &str, message_id: &str);
}

/// Monotonic per-`(chat_id, message_id)` sequence counter starting at 1.
#[derive(Debug, Default)]
pub struct SequenceAllocator {
    counters: Mutex<HashMap<(String, String), i64>>,
}

impl SequenceAllocator {
    /// Allocate the next sequence number for the message stream.
    #[must_use]
    pub fn next(&self, chat_id: &str, message_id: &str) -> i64 {
        let mut counters = self.counters.lock().unwrap_or_else(PoisonError::into_inner);
        let counter = counters
            .entry((chat_id.to_string(), message_id.to_string()))
            .or_insert(0);
        *counter += 1;
        *counter
    }

    /// Drop the baseline so the next stream starts at 1 again.
    pub fn clear(&self, chat_id: &str, message_id: &str) {
        self.counters
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&(chat_id.to_string(), message_id.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_starts_at_one_and_increments_per_message() {
        let alloc = SequenceAllocator::default();
        assert_eq!(alloc.next("c1", "m1"), 1);
        assert_eq!(alloc.next("c1", "m1"), 2);
        assert_eq!(alloc.next("c1", "m2"), 1);
        assert_eq!(alloc.next("c2", "m1"), 1);
        assert_eq!(alloc.next("c1", "m1"), 3);
    }

    #[test]
    fn sequence_clear_restarts_at_one() {
        let alloc = SequenceAllocator::default();
        assert_eq!(alloc.next("c1", "m1"), 1);
        assert_eq!(alloc.next("c1", "m1"), 2);
        alloc.clear("c1", "m1");
        assert_eq!(alloc.next("c1", "m1"), 1);
    }
}
