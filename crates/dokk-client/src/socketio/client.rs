//! [`SocketIoRealtime`] client struct and [`RealtimeTransport`] impl.
//!
//! The native engine lives in [`super::native`] (R7 cfg-gated). WASM /
//! feature-off builds keep an R6 stub returning [`DokkClientError::NotImplemented`].

#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
use std::sync::{Arc, Mutex as StdMutex};

use async_trait::async_trait;
use tokio::sync::broadcast;

use crate::auth::SessionTokens;
use crate::error::DokkClientError;
use crate::realtime::{
    RealtimeEvent, RealtimeEventReceiver, RealtimeTransport, REALTIME_CHANNEL_CAPACITY,
};

#[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
use crate::realtime::REALTIME_NOT_IMPLEMENTED_HINT;

#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
use super::native::{NativeState, SocketIoConfig};

/// Socket.IO endpoint path (websocket-only; trailing slash is the
/// socket.io-client convention, normalized by the builder).
pub const SOCKETIO_PATH: &str = "/ws/socket.io/";

/// `socketio-next`-backed [`RealtimeTransport`] (native+realtime; R6 stub otherwise, R9 clean Debug).
pub struct SocketIoRealtime {
    pub(super) base: String,
    events_tx: broadcast::Sender<RealtimeEvent>,
    #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
    pub(super) state: Arc<NativeState>,
    #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
    pub(super) config: SocketIoConfig,
}

impl std::fmt::Debug for SocketIoRealtime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SocketIoRealtime")
            .field("base", &self.base)
            .field("connected", &self.sid().is_some())
            .finish_non_exhaustive()
    }
}

impl SocketIoRealtime {
    /// Build a realtime client for a server URL (`http`/`https`; the
    /// socket.io path `/ws/socket.io` is appended by the engine).
    ///
    /// # Errors
    ///
    /// [`DokkClientError::NotConfigured`] when the URL is invalid or not
    /// `http`/`https`.
    pub fn new(server_url: &str) -> Result<Self, DokkClientError> {
        let parsed = url::Url::parse(server_url)
            .map_err(|e| DokkClientError::NotConfigured(format!("invalid server URL: {e}")))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(DokkClientError::NotConfigured(format!(
                "unsupported URL scheme `{}`",
                parsed.scheme()
            )));
        }
        let mut base = parsed.as_str().to_string();
        while base.ends_with('/') {
            base.pop();
        }
        let (events_tx, _) = broadcast::channel(REALTIME_CHANNEL_CAPACITY);
        Ok(Self {
            base,
            #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
            state: Arc::new(NativeState {
                token: super::token_store::TokenStore::new(),
                rooms: StdMutex::new(std::collections::BTreeSet::new()),
                tracker: StdMutex::new(super::sequence::SequenceTracker::default()),
                client: StdMutex::new(None),
                events_tx: events_tx.clone(),
            }),
            #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
            config: SocketIoConfig::default(),
            events_tx,
        })
    }

    /// As [`SocketIoRealtime::new`], with explicit connection knobs.
    ///
    /// # Errors
    ///
    /// As [`SocketIoRealtime::new`].
    #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
    pub fn with_config(server_url: &str, config: SocketIoConfig) -> Result<Self, DokkClientError> {
        let mut realtime = Self::new(server_url)?;
        realtime.config = config;
        Ok(realtime)
    }

    /// The socket.io connection id (**sid**) — the value completions must
    /// send as `session_id` while a realtime connection exists (rule 3,
    /// audit §2.1). `None` while disconnected or reconnecting; never
    /// fabricated, and never the PKCE auth-session id.
    ///
    /// # Panics
    ///
    /// Only if another thread panicked while holding the client-slot lock
    /// (impossible in this crate: critical sections never panic).
    #[must_use]
    pub fn sid(&self) -> Option<String> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
        {
            self.state
                .client
                .lock()
                .expect("client slot poisoned")
                .as_ref()
                .and_then(socketio_next::Client::id)
        }
        #[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
        {
            None
        }
    }
}

#[async_trait]
impl RealtimeTransport for SocketIoRealtime {
    async fn connect(&self, session: &SessionTokens) -> Result<(), DokkClientError> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
        {
            self.connect_native(session).await
        }
        #[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
        {
            let _ = session;
            Err(DokkClientError::NotImplemented(
                REALTIME_NOT_IMPLEMENTED_HINT.into(),
            ))
        }
    }

    async fn join_chat(&self, chat_id: &str) -> Result<(), DokkClientError> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
        {
            self.room_request(chat_id, true).await
        }
        #[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
        {
            let _ = chat_id;
            Err(DokkClientError::NotImplemented(
                REALTIME_NOT_IMPLEMENTED_HINT.into(),
            ))
        }
    }

    async fn leave_chat(&self, chat_id: &str) -> Result<(), DokkClientError> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
        {
            self.room_request(chat_id, false).await
        }
        #[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
        {
            let _ = chat_id;
            Err(DokkClientError::NotImplemented(
                REALTIME_NOT_IMPLEMENTED_HINT.into(),
            ))
        }
    }

    async fn rotate_token(&self, session: &SessionTokens) -> Result<(), DokkClientError> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
        {
            self.rotate_token_native(session).await
        }
        #[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
        {
            let _ = session;
            Err(DokkClientError::NotImplemented(
                REALTIME_NOT_IMPLEMENTED_HINT.into(),
            ))
        }
    }

    async fn disconnect(&self) -> Result<(), DokkClientError> {
        #[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
        {
            self.disconnect_native().await
        }
        #[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
        {
            Err(DokkClientError::NotImplemented(
                REALTIME_NOT_IMPLEMENTED_HINT.into(),
            ))
        }
    }

    fn events(&self) -> RealtimeEventReceiver {
        self.events_tx.subscribe()
    }
}
