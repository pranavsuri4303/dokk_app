//! [`RealtimeTransport`] trait — the realtime seam (rule 2). `connect()` takes
//! `SessionTokens`, not `AuthSource`, so API keys can never reach the socket.

use async_trait::async_trait;
use tokio::sync::broadcast;

use super::envelope::REALTIME_CHANNEL_CAPACITY;
use super::events::RealtimeEventReceiver;
use crate::auth::SessionTokens;
use crate::error::DokkClientError;

/// Real-time seam implemented by the socket.io client (Lane 1.1).
///
/// Object-safe, ungated (R7): compiles on WASM; native clients are cfg-gated.
#[async_trait]
pub trait RealtimeTransport: Send + Sync {
    /// Connect for a session credential (CONNECT sends `{"token": <JWT>}`).
    async fn connect(&self, session: &SessionTokens) -> Result<(), DokkClientError>;

    /// Join a chat's event room (emit `events:chat` → boolean ack).
    async fn join_chat(&self, chat_id: &str) -> Result<(), DokkClientError>;

    /// Leave a chat's event room.
    async fn leave_chat(&self, chat_id: &str) -> Result<(), DokkClientError>;

    /// Rotate the access token in place via `user-join`.
    /// Never use `session:refresh` — it is browser-cookie-only.
    async fn rotate_token(&self, session: &SessionTokens) -> Result<(), DokkClientError>;

    /// Close the connection and release resources.
    async fn disconnect(&self) -> Result<(), DokkClientError>;

    /// Stream of decoded events. Multiple receivers see the same events.
    fn events(&self) -> RealtimeEventReceiver;
}

/// Placeholder: returns [`DokkClientError::NotImplemented`] for every method.
#[derive(Debug, Default)]
pub struct UnimplementedRealtime;

/// Hint used by all placeholder methods. Native-only behind `realtime` feature;
/// WASM keeps this stub (R6/R7).
pub const REALTIME_NOT_IMPLEMENTED_HINT: &str =
    "socket.io realtime is native-only: build dokk-client with the `realtime` feature (socketio-next =0.2.1); WASM keeps this stub";

#[async_trait]
impl RealtimeTransport for UnimplementedRealtime {
    async fn connect(&self, _session: &SessionTokens) -> Result<(), DokkClientError> {
        Err(DokkClientError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    async fn join_chat(&self, _chat_id: &str) -> Result<(), DokkClientError> {
        Err(DokkClientError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    async fn leave_chat(&self, _chat_id: &str) -> Result<(), DokkClientError> {
        Err(DokkClientError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    async fn rotate_token(&self, _session: &SessionTokens) -> Result<(), DokkClientError> {
        Err(DokkClientError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    async fn disconnect(&self) -> Result<(), DokkClientError> {
        Err(DokkClientError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    fn events(&self) -> RealtimeEventReceiver {
        // Channel with no sender: receivers immediately report Lagged/Empty.
        let (_tx, rx) = broadcast::channel(REALTIME_CHANNEL_CAPACITY);
        rx
    }
}
