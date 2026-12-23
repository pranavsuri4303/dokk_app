//! The [`RealtimeTransport`] trait — the real-time seam implemented by the
//! Lane 1.1 socket.io client.
//!
//! ## Contract rule 2, encoded in the signature
//!
//! socket.io **rejects `sk-...` API keys**. [`RealtimeTransport::connect`]
//! takes `&SessionTokens` — the native-client PKCE session — so it is
//! *structurally impossible* to point an API key at the socket transport.
//!
//! ## Scope of this module
//!
//! The seam trait. CONNECT auth dict, chat-room join/leave, token rotation,
//! and disconnect. Envelope **decoding**, sequence tracking / gap→resync,
//! reconnect, and token rotation plumbing live in
//! [`crate::socketio`] (Lane 1.1, behind `socketio-next =0.2.1` adopted by
//! `docs/spikes/socketio-client.md`; native-only under the `realtime`
//! Cargo feature, R7 — WASM keeps the stub).

use async_trait::async_trait;
use tokio::sync::broadcast;

use super::envelope::REALTIME_CHANNEL_CAPACITY;
use super::events::RealtimeEventReceiver;
use crate::auth::SessionTokens;
use crate::error::OwuiError;

/// The real-time seam implemented by the Lane 1.1 socket.io client.
///
/// Object-safe (via `async_trait`), async, and **ungated** (R7): the trait
/// compiles on WASM; concrete native clients are cfg-gated in their own
/// modules.
#[async_trait]
pub trait RealtimeTransport: Send + Sync {
    /// Establish the socket.io connection for a **session** credential.
    ///
    /// Note the parameter type: `SessionTokens`, not `AuthSource` — contract
    /// rule 2 (API keys never reach the socket). CONNECT carries
    /// `{"token": <access JWT>}`.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Network`] on connect failure, [`OwuiError::Auth`] when the
    /// session is rejected.
    async fn connect(&self, session: &SessionTokens) -> Result<(), OwuiError>;

    /// Join a chat's event room: emit `events:chat`
    /// `{chat_id, data:{type:"join"}}` and await the **boolean** ack.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Network`] when disconnected; [`OwuiError::Auth`] when the
    /// server refuses the join.
    async fn join_chat(&self, chat_id: &str) -> Result<(), OwuiError>;

    /// Leave a chat's event room: emit `events:chat`
    /// `{chat_id, data:{type:"leave"}}` and await the boolean ack.
    ///
    /// # Errors
    ///
    /// As [`RealtimeTransport::join_chat`].
    async fn leave_chat(&self, chat_id: &str) -> Result<(), OwuiError>;

    /// Rotate the access token in place: emit `user-join`
    /// `{"auth":{"token":<new>}}` (object ack `{id,name}`). Never use
    /// `session:refresh` — it is browser-cookie-only.
    ///
    /// # Errors
    ///
    /// As [`RealtimeTransport::connect`].
    async fn rotate_token(&self, session: &SessionTokens) -> Result<(), OwuiError>;

    /// Close the connection and release resources.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Network`] on a failed close handshake.
    async fn disconnect(&self) -> Result<(), OwuiError>;

    /// Stream of decoded events. Multiple receivers see the same events.
    fn events(&self) -> RealtimeEventReceiver;
}

/// Placeholder implementation used until the socket.io client lands.
#[derive(Debug, Default)]
pub struct UnimplementedRealtime;

/// Hint shared by every placeholder method. The socket.io engine itself
/// lives in [`crate::socketio`] (native-only, cargo feature `realtime`);
/// this placeholder remains for WASM and feature-off builds (R6/R7).
pub const REALTIME_NOT_IMPLEMENTED_HINT: &str =
    "socket.io realtime is native-only: build dokk-owui with the `realtime` feature (socketio-next =0.2.1); WASM keeps this stub";

#[async_trait]
impl RealtimeTransport for UnimplementedRealtime {
    async fn connect(&self, _session: &SessionTokens) -> Result<(), OwuiError> {
        Err(OwuiError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    async fn join_chat(&self, _chat_id: &str) -> Result<(), OwuiError> {
        Err(OwuiError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    async fn leave_chat(&self, _chat_id: &str) -> Result<(), OwuiError> {
        Err(OwuiError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    async fn rotate_token(&self, _session: &SessionTokens) -> Result<(), OwuiError> {
        Err(OwuiError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    async fn disconnect(&self) -> Result<(), OwuiError> {
        Err(OwuiError::NotImplemented(
            REALTIME_NOT_IMPLEMENTED_HINT.into(),
        ))
    }

    fn events(&self) -> RealtimeEventReceiver {
        // Channel with no sender: receivers immediately report Lagged/Empty.
        let (_tx, rx) = broadcast::channel(REALTIME_CHANNEL_CAPACITY);
        rx
    }
}
