use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicU8};
use std::sync::{Arc, Mutex as StdMutex, OnceLock, Weak};
use std::time::Duration;

use dokk_client::auth::{PendingLogin, SessionRefresher, SessionTokens};
use dokk_client::transport::Transport;
use dokk_client::{AuthSource, DokkClient, DokkClientError, SocketIoRealtime};

use super::super::{DokkController, DokkError};
use super::inner::{SessionInner, SessionRealtime, SessionTransport};
use super::store::{session_from_blob, DokkSessionStore, LOGIN_NOT_STARTED, REFRESH_TICK};

pub(crate) struct Subscription {
    pub(crate) chat_id: String,
    pub(crate) handle: tokio::task::JoinHandle<()>,
}

pub(crate) struct LoginSlot {
    pub(crate) url_rx: Option<tokio::sync::oneshot::Receiver<String>>,
    pub(crate) approve_url: Option<String>,
    pub(crate) handle: Option<tokio::task::JoinHandle<Result<PendingLogin, DokkClientError>>>,
}

/// Per-controller session state (side table; `controller.rs` is frozen).
pub(crate) struct SessionState {
    pub(crate) inner: Arc<SessionInner>,
    pub(crate) client: DokkClient,
    pub(crate) runtime: OnceLock<tokio::runtime::Handle>,
    pub(crate) subscriptions: StdMutex<HashMap<u64, Subscription>>,
    pub(crate) next_sub_id: AtomicU64,
    pub(crate) login_slot: StdMutex<Option<LoginSlot>>,
    pub(crate) login_phase: AtomicU8,
    pub(crate) refresh_handle: StdMutex<Option<tokio::task::JoinHandle<()>>>,
    pub(crate) controller: Weak<DokkController>,
    pub(crate) key: usize,
}

impl SessionState {
    /// The shared core runtime handle, captured once via `dispatch` (the
    /// frozen constructor seam exposes no sync handle accessor).
    pub(crate) async fn ensure_runtime(
        &self,
        controller: &DokkController,
    ) -> Result<tokio::runtime::Handle, DokkError> {
        if let Some(handle) = self.runtime.get() {
            return Ok(handle.clone());
        }
        let handle = controller
            .dispatch(|_| async move { Ok(tokio::runtime::Handle::current()) })
            .await?;
        let _ = self.runtime.set(handle.clone());
        Ok(handle)
    }

    pub(crate) async fn ensure_refresh_loop(
        self: &Arc<Self>,
        controller: &DokkController,
    ) -> Result<(), DokkError> {
        let runtime = self.ensure_runtime(controller).await?;
        self.start_refresh_loop(&runtime, REFRESH_TICK);
        Ok(())
    }

    /// Idempotent: keeps one live loop per controller.
    pub(crate) fn start_refresh_loop(
        self: &Arc<Self>,
        runtime: &tokio::runtime::Handle,
        interval: Duration,
    ) {
        let mut slot = self.refresh_handle.lock().expect("refresh handle poisoned");
        if slot.as_ref().is_some_and(|h| !h.is_finished()) {
            return;
        }
        let weak = self.controller.clone();
        let state = Arc::clone(self);
        *slot = Some(runtime.spawn(async move {
            loop {
                tokio::time::sleep(interval).await;
                if weak.strong_count() == 0 {
                    state.shutdown().await;
                    sessions()
                        .lock()
                        .expect("session table poisoned")
                        .remove(&state.key);
                    break;
                }
                if state.inner.current_tokens().await.is_some() {
                    if let Err(err) = state.inner.fresh_tokens().await {
                        tracing::warn!(%err, "session refresh tick failed");
                    }
                }
            }
        }));
    }

    /// Abort every subscription pump and drop the socket (logout/shutdown).
    pub(crate) async fn shutdown(&self) {
        let entries: Vec<Subscription> = self
            .subscriptions
            .lock()
            .expect("subscription table poisoned")
            .drain()
            .map(|(_, sub)| sub)
            .collect();
        for entry in entries {
            entry.handle.abort();
        }
        if let Err(err) = self.inner.realtime.disconnect().await {
            tracing::warn!(%err, "realtime disconnect on shutdown failed");
        }
    }

    pub(crate) fn abort_refresh_loop(&self) {
        if let Some(handle) = self
            .refresh_handle
            .lock()
            .expect("refresh handle poisoned")
            .take()
        {
            handle.abort();
        }
    }
}

pub(crate) fn sessions() -> &'static StdMutex<HashMap<usize, Arc<SessionState>>> {
    static SESSIONS: OnceLock<StdMutex<HashMap<usize, Arc<SessionState>>>> = OnceLock::new();
    SESSIONS.get_or_init(|| StdMutex::new(HashMap::new()))
}

/// Session state for a controller, or `None` for legacy API-key construction.
pub(crate) fn session_state(controller: &DokkController) -> Option<Arc<SessionState>> {
    let key = std::ptr::from_ref(controller) as usize;
    let mut table = sessions().lock().expect("session table poisoned");
    table.retain(|_, state| state.controller.strong_count() > 0);
    table.get(&key).cloned()
}

pub(crate) fn register(controller: &Arc<DokkController>, state: Arc<SessionState>) {
    let key = Arc::as_ptr(controller).cast::<()>() as usize;
    debug_assert_eq!(key, state.key);
    sessions()
        .lock()
        .expect("session table poisoned")
        .insert(key, state);
}

#[uniffi::export]
impl DokkController {
    /// Session-aware controller (rule 2): loads the stored PKCE blob from the
    /// Swift-owned store and prepares REST refresh + socket.io. Call
    /// `login()` / `login_prompt()` when no session is stored.
    ///
    /// # Errors
    ///
    /// [`DokkError::NotConfigured`] when `server_url` is invalid.
    #[uniffi::constructor]
    // UniFFI's Swift signature requires owned `String` parameters.
    #[allow(clippy::needless_pass_by_value)]
    pub fn with_session(
        server_url: String,
        store: Arc<dyn DokkSessionStore>,
    ) -> Result<Arc<Self>, DokkError> {
        // Validates the URL fallibly (with_transport would panic).
        let realtime = Arc::new(SocketIoRealtime::new(&server_url)?);
        let http: Arc<dyn Transport> =
            Arc::new(dokk_client::transport::HttpTransport::new(&server_url)?);
        let stored = store.load().and_then(|blob| session_from_blob(&blob));
        let inner = Arc::new(SessionInner {
            tokens: tokio::sync::Mutex::new(stored.clone()),
            http: Arc::clone(&http),
            refresher: SessionRefresher::new(),
            store: Some(store),
            realtime: Arc::clone(&realtime) as Arc<dyn SessionRealtime>,
        });
        let transport = Arc::new(SessionTransport {
            inner: Arc::clone(&inner),
            http,
        });
        let auth = AuthSource::Session(stored.unwrap_or(SessionTokens {
            session_id: String::new(),
            access_token: String::new(),
            refresh_token: None,
            expires_at_unix_ms: 0,
            refresh_expires_at_unix_ms: 0,
        }));
        let controller = Arc::new(Self::with_transport(&server_url, transport, auth));
        // Base-URL handle for the login flow; requests ride the decorated
        // client, so this one never presents a credential.
        let client = DokkClient::new(&server_url, Arc::clone(&inner.http), AuthSource::Anonymous)?;
        let state = Arc::new(SessionState {
            inner,
            client,
            runtime: OnceLock::new(),
            subscriptions: StdMutex::new(HashMap::new()),
            next_sub_id: AtomicU64::new(0),
            login_slot: StdMutex::new(None),
            login_phase: AtomicU8::new(LOGIN_NOT_STARTED),
            refresh_handle: StdMutex::new(None),
            controller: Arc::downgrade(&controller),
            key: Arc::as_ptr(&controller).cast::<()>() as usize,
        });
        register(&controller, state);
        Ok(controller)
    }
}
