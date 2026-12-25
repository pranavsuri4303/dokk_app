//! [`RealtimeHandle`] implementation over the `socketioxide` server.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use socketioxide::socket::Sid;
use socketioxide::SocketIo;
use uuid::Uuid;

use crate::error::ServerError;
use crate::realtime::chat_events::{chat_room, user_room};
use crate::store::realtime::{RealtimeHandle, SequenceAllocator};

/// `socketioxide`-backed broadcast handle handed to other server lanes.
pub struct SocketIoRealtime {
    pub(crate) io: SocketIo,
    pub(crate) sequences: Arc<SequenceAllocator>,
}

fn namespace_missing() -> ServerError {
    ServerError::Internal("socket.io default namespace not registered".into())
}

fn emit_failed(err: impl std::fmt::Display) -> ServerError {
    ServerError::Internal(format!("realtime emit failed: {err}"))
}

#[async_trait]
impl RealtimeHandle for SocketIoRealtime {
    async fn send_to_chat(
        &self,
        chat_id: &str,
        event: &str,
        payload: Value,
        skip_sid: Option<&str>,
    ) -> Result<(), ServerError> {
        let mut operators = self
            .io
            .of("/")
            .ok_or_else(namespace_missing)?
            .to(chat_room(chat_id));
        if let Some(sid) = skip_sid {
            // Every socket joins a sid room on connect, so `except(sid)` mirrors
            // the vendor `skip_sid` emit argument.
            operators = operators.except(sid.to_string());
        }
        operators.emit(event, &payload).await.map_err(emit_failed)
    }

    async fn send_to_user(
        &self,
        user_id: Uuid,
        event: &str,
        payload: Value,
    ) -> Result<(), ServerError> {
        self.io
            .of("/")
            .ok_or_else(namespace_missing)?
            .to(user_room(user_id))
            .emit(event, &payload)
            .await
            .map_err(emit_failed)
    }

    async fn send_to_sid(&self, sid: &str, event: &str, payload: Value) -> Result<(), ServerError> {
        let Ok(sid) = sid.parse::<Sid>() else {
            return Ok(());
        };
        if let Some(socket) = self.io.get_socket(sid) {
            socket.emit(event, &payload).map_err(emit_failed)?;
        }
        Ok(())
    }

    fn next_sequence(&self, chat_id: &str, message_id: &str) -> i64 {
        self.sequences.next(chat_id, message_id)
    }

    fn clear_sequence(&self, chat_id: &str, message_id: &str) {
        self.sequences.clear(chat_id, message_id);
    }
}
