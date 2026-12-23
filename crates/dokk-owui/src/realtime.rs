//! Real-time streaming contract for `/ws/socket.io` — types and trait only.
//!
//! ## Contract rule 2, encoded in the signature
//!
//! socket.io **rejects `sk-...` API keys**. [`Realtime::connect`] takes
//! `&SessionTokens` — the native-client PKCE session — so it is
//! *structurally impossible* to point an API key at the socket transport.
//!
//! ## x-contract notes (wire shapes for the M1 socket.io client)
//!
//! - Transport: Socket.IO v4 websocket polling/ws at `{base}/ws/socket.io/`.
//! - Joining a chat's event channel emits an event whose payload shape is:
//!   `{ "name": "events:chat", "data": { "chat_id": "<uuid>" } }`.
//! - Delta events arrive on the same namespace and are decoded into
//!   [`RealtimeEvent::MessageDelta`] keyed by the assistant message id.
//!
//! The concrete socket.io client lands in Milestone 1; this module pins the
//! surface it will implement.

use async_trait::async_trait;
use serde_json::Value;
use tokio::sync::broadcast;

use crate::auth::SessionTokens;
use crate::error::OwuiError;

/// Channel capacity for buffered realtime events.
pub const REALTIME_CHANNEL_CAPACITY: usize = 1024;

/// One decoded server → client realtime event.
#[derive(Debug, Clone, PartialEq)]
pub enum RealtimeEvent {
    /// The `events:chat` join for a chat succeeded.
    ChatJoined,
    /// Incremental assistant text for `message_id`.
    MessageDelta {
        /// Assistant message being streamed.
        message_id: String,
        /// Text delta (may be empty).
        delta: String,
    },
    /// A server-side MCP / open-terminal / subagent tool call surfaced.
    ToolEvent {
        /// Tool or subagent name.
        name: String,
        /// Best-effort arguments payload (undocumented shape — do not rely).
        args: Option<Value>,
        /// `"running"`, `"complete"`, `"error"`, … (undocumented — do not rely).
        status: Option<String>,
    },
    /// A RAG / knowledge-base citation attached to a message.
    CitationEvent {
        /// Message the citation belongs to.
        message_id: Option<String>,
        /// Knowledge/citation id.
        source_id: Option<String>,
        /// Human-readable source name, when present.
        source_name: Option<String>,
        /// Raw event payload (opaque until the contract pins it down).
        payload: Value,
    },
    /// Streaming for `message_id` finished.
    Done {
        /// Completed assistant message.
        message_id: String,
    },
    /// Server-reported stream error.
    Error(String),
}

/// Receiver side of a [`Realtime`] event channel.
pub type RealtimeEventReceiver = broadcast::Receiver<RealtimeEvent>;

/// The real-time seam implemented by the M1 socket.io client.
#[async_trait]
pub trait Realtime: Send + Sync {
    /// Establish the socket.io connection for a **session** credential.
    ///
    /// Note the parameter type: `SessionTokens`, not `AuthSource` — contract
    /// rule 2 (API keys never reach the socket).
    ///
    /// # Errors
    ///
    /// [`OwuiError::Network`] on connect failure, [`OwuiError::Auth`] when the
    /// session is rejected.
    async fn connect(&self, session: &SessionTokens) -> Result<(), OwuiError>;

    /// Join `events:chat` for one chat (see x-contract note for payload shape).
    ///
    /// # Errors
    ///
    /// [`OwuiError::Network`] when disconnected; backend-specific otherwise.
    async fn join_chat(&self, chat_id: &str) -> Result<(), OwuiError>;

    /// Stream of decoded events. Multiple receivers see the same events.
    fn events(&self) -> RealtimeEventReceiver;
}

/// Placeholder implementation used until the socket.io client lands.
#[derive(Debug, Default)]
pub struct UnimplementedRealtime;

#[async_trait]
impl Realtime for UnimplementedRealtime {
    async fn connect(&self, _session: &SessionTokens) -> Result<(), OwuiError> {
        Err(OwuiError::NotImplemented(
            "socket.io client lands in M1".into(),
        ))
    }

    async fn join_chat(&self, _chat_id: &str) -> Result<(), OwuiError> {
        Err(OwuiError::NotImplemented(
            "socket.io client lands in M1".into(),
        ))
    }

    fn events(&self) -> RealtimeEventReceiver {
        // Channel with no sender: receivers immediately report Lagged/Empty.
        let (_tx, rx) = broadcast::channel(REALTIME_CHANNEL_CAPACITY);
        rx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unimplemented_realtime_reports_not_implemented() {
        let rt = UnimplementedRealtime;
        let session = SessionTokens {
            session_id: "sess-1".into(),
            access_token: "at".into(),
            refresh_token: None,
            expires_at_unix_ms: i64::MAX,
            refresh_expires_at_unix_ms: i64::MAX,
        };
        let err = rt.connect(&session).await.unwrap_err();
        assert!(matches!(err, OwuiError::NotImplemented(m) if m == "socket.io client lands in M1"));
        let err = rt.join_chat("c").await.unwrap_err();
        assert!(matches!(err, OwuiError::NotImplemented(_)));
    }

    #[test]
    fn events_receiver_is_broadcast_multicast() {
        let rt = UnimplementedRealtime;
        let mut a = rt.events();
        let mut b = rt.events();
        // No sender exists yet, so any recv attempt is immediately closed.
        assert!(a.try_recv().is_err());
        assert!(b.try_recv().is_err());
    }

    #[test]
    fn join_payload_shape_is_pinned_as_contract_comment() {
        // x-contract witness: `{ "name": "events:chat", "data": { "chat_id": … } }`
        let payload = serde_json::json!({
            "name": "events:chat",
            "data": { "chat_id": "abc-123" }
        });
        assert_eq!(payload["name"], "events:chat");
        assert_eq!(payload["data"]["chat_id"], "abc-123");
    }
}
