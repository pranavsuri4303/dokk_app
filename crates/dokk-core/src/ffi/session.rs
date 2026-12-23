//! Lane 1.4 session machinery: the Swift-Keychain store seam, session-aware
//! construction, and the shared REST+socket refresh loop (rule 2).
//!
//! `controller.rs` is frozen (R2), so session state lives in a side table
//! keyed by the controller's address; entries hold a `Weak` to the controller
//! and are pruned once Swift releases it. REST refresh rides the existing
//! `Transport` seam (P3): [`SessionTransport`] ensures fresh tokens before
//! every session-authed request, sharing one `SessionRefresher` with the
//! background loop so REST and socket.io never present divergent tokens.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, AtomicU8};
use std::sync::{Arc, Mutex as StdMutex, OnceLock, Weak};
use std::time::Duration;

use dokk_owui::auth::{PendingLogin, SessionRefresher, SessionTokens};
use dokk_owui::transport::{ByteStream, Transport, TransportRequest, TransportResponse};
use dokk_owui::{AuthSource, OwuiClient, OwuiError, RealtimeTransport, SocketIoRealtime};

use super::{DokkController, DokkError};

/// Schema version of the persisted session blob (migrate on bump).
pub(crate) const SESSION_BLOB_VERSION: u64 = 1;
/// Refresh-loop cadence; `ensure_fresh` only acts inside the lead window.
pub(crate) const REFRESH_TICK: Duration = Duration::from_secs(30);

pub(crate) const LOGIN_NOT_STARTED: u8 = 0;
pub(crate) const LOGIN_PENDING: u8 = 1;
pub(crate) const LOGIN_APPROVED: u8 = 2;
pub(crate) const LOGIN_FAILED: u8 = 3;

/// Swift-owned persistence seam (packaging spike §2.2): Rust loads/saves/
/// clears ONE versioned JSON blob; Swift stores it in the Keychain. Sync
/// callbacks arrive off-main and are never invoked under a Rust lock.
// `with_foreign` (not the legacy `callback_interface`, which is Box-only in
// uniffi 0.33): Arc-shareable foreign impls; sync methods avoid the Swift 6
// async foreign-trait codegen bug the spike warns about.
#[uniffi::export(with_foreign)]
pub trait DokkSessionStore: Send + Sync {
    /// The stored blob, or `None` when absent or unreadable.
    fn load(&self) -> Option<String>;
    /// Persist the whole blob, replacing any prior value.
    fn save(&self, blob: String);
    /// Remove the stored blob (logout).
    fn clear(&self);
}

/// Serialize tokens into the versioned blob. Never logged (R9).
pub(crate) fn session_to_blob(tokens: &SessionTokens) -> String {
    serde_json::json!({ "version": SESSION_BLOB_VERSION, "tokens": tokens }).to_string()
}

/// Parse a versioned blob; unknown versions/corrupt JSON read as absent.
pub(crate) fn session_from_blob(blob: &str) -> Option<SessionTokens> {
    let value: serde_json::Value = serde_json::from_str(blob).ok()?;
    if value.get("version")?.as_u64()? != SESSION_BLOB_VERSION {
        return None;
    }
    serde_json::from_value(value.get("tokens")?.clone()).ok()
}

/// `RealtimeTransport` plus the sid accessor (sid lives on the concrete
/// `SocketIoRealtime`, not the trait; completions need it — rule 3).
pub(crate) trait SessionRealtime: RealtimeTransport {
    fn socket_sid(&self) -> Option<String>;
}

impl SessionRealtime for SocketIoRealtime {
    fn socket_sid(&self) -> Option<String> {
        self.sid()
    }
}

/// Token state shared by the REST decorator, the refresh loop, and login.
pub(crate) struct SessionInner {
    pub(crate) tokens: tokio::sync::Mutex<Option<SessionTokens>>,
    /// Raw transport for the Anonymous refresh endpoint (no decorator cycle).
    pub(crate) http: Arc<dyn Transport>,
    refresher: SessionRefresher,
    pub(crate) store: Option<Arc<dyn DokkSessionStore>>,
    pub(crate) realtime: Arc<dyn SessionRealtime>,
}

impl SessionInner {
    pub(crate) async fn current_tokens(&self) -> Option<SessionTokens> {
        self.tokens.lock().await.clone()
    }

    /// Fresh tokens for a request or rotation; single-flight refresh, then
    /// adopt (persist + socket rotation) when they changed.
    pub(crate) async fn fresh_tokens(&self) -> Result<SessionTokens, OwuiError> {
        let current = self.current_tokens().await.ok_or_else(|| {
            OwuiError::NotConfigured("PKCE session required — run dokk login".into())
        })?;
        let fresh = self
            .refresher
            .ensure_fresh(self.http.as_ref(), &current)
            .await?;
        self.adopt_if_changed(fresh.clone()).await;
        Ok(fresh)
    }

    /// Store tokens, persist via the callback, rotate the live socket.
    /// No lock is held across the foreign callback or the socket ack.
    pub(crate) async fn adopt(&self, tokens: SessionTokens) {
        {
            *self.tokens.lock().await = Some(tokens.clone());
        }
        self.persist_and_rotate(&tokens).await;
    }

    /// Adopt only when the slot differs: concurrent refresh callers share one
    /// refresh AND one persist/rotation (the slot comparison is under lock).
    async fn adopt_if_changed(&self, tokens: SessionTokens) {
        {
            let mut slot = self.tokens.lock().await;
            if slot.as_ref() == Some(&tokens) {
                return;
            }
            *slot = Some(tokens.clone());
        }
        self.persist_and_rotate(&tokens).await;
    }

    async fn persist_and_rotate(&self, tokens: &SessionTokens) {
        if let Some(store) = &self.store {
            store.save(session_to_blob(tokens));
        }
        if self.realtime.socket_sid().is_some() {
            if let Err(err) = self.realtime.rotate_token(tokens).await {
                tracing::warn!(%err, "socket rotation failed; reconnecting with fresh token");
                if let Err(err) = self.realtime.connect(tokens).await {
                    tracing::warn!(%err, "socket reconnect after rotation failure failed");
                }
            }
        }
    }
}

/// REST refresh behind the existing `Transport` seam: session-authed
/// requests are re-credentialed with fresh tokens just before the wire.
pub(crate) struct SessionTransport {
    inner: Arc<SessionInner>,
    http: Arc<dyn Transport>,
}

impl SessionTransport {
    async fn prepare(&self, req: &mut TransportRequest) -> Result<(), OwuiError> {
        if matches!(req.auth, AuthSource::Session(_)) {
            req.auth = AuthSource::Session(self.inner.fresh_tokens().await?);
        }
        Ok(())
    }
}

// Manual async-trait desugaring: `async-trait` is not a dokk-core dependency
// and Cargo.toml is frozen (R2).
impl Transport for SessionTransport {
    fn request<'life0, 'async_trait>(
        &'life0 self,
        mut req: TransportRequest,
    ) -> Pin<Box<dyn Future<Output = Result<TransportResponse, OwuiError>> + Send + 'async_trait>>
    where
        'life0: 'async_trait,
        Self: 'async_trait,
    {
        Box::pin(async move {
            self.prepare(&mut req).await?;
            self.http.request(req).await
        })
    }

    fn stream<'life0, 'async_trait>(
        &'life0 self,
        mut req: TransportRequest,
    ) -> Pin<Box<dyn Future<Output = Result<ByteStream, OwuiError>> + Send + 'async_trait>>
    where
        'life0: 'async_trait,
        Self: 'async_trait,
    {
        Box::pin(async move {
            self.prepare(&mut req).await?;
            self.http.stream(req).await
        })
    }
}

pub(crate) struct Subscription {
    pub(crate) chat_id: String,
    pub(crate) handle: tokio::task::JoinHandle<()>,
}

pub(crate) struct LoginSlot {
    pub(crate) url_rx: Option<tokio::sync::oneshot::Receiver<String>>,
    pub(crate) approve_url: Option<String>,
    pub(crate) handle: Option<tokio::task::JoinHandle<Result<PendingLogin, OwuiError>>>,
}

/// Per-controller session state (side table; `controller.rs` is frozen).
pub(crate) struct SessionState {
    pub(crate) inner: Arc<SessionInner>,
    pub(crate) client: OwuiClient,
    pub(crate) runtime: OnceLock<tokio::runtime::Handle>,
    pub(crate) subscriptions: StdMutex<HashMap<u64, Subscription>>,
    pub(crate) next_sub_id: AtomicU64,
    pub(crate) login_slot: StdMutex<Option<LoginSlot>>,
    pub(crate) login_phase: AtomicU8,
    refresh_handle: StdMutex<Option<tokio::task::JoinHandle<()>>>,
    controller: Weak<DokkController>,
    key: usize,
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

fn sessions() -> &'static StdMutex<HashMap<usize, Arc<SessionState>>> {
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

fn register(controller: &Arc<DokkController>, state: Arc<SessionState>) {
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
            Arc::new(dokk_owui::transport::HttpTransport::new(&server_url)?);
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
        let client = OwuiClient::new(&server_url, Arc::clone(&inner.http), AuthSource::Anonymous)?;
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

#[cfg(test)]
pub(crate) mod fixtures {
    //! Synthetic session fixtures shared by the Lane 1.4 domain tests (R9).

    use super::*;
    use dokk_owui::realtime::{RealtimeEvent, RealtimeEventReceiver, REALTIME_CHANNEL_CAPACITY};
    use dokk_owui::MockTransport;
    use std::sync::atomic::Ordering;

    pub(crate) const SESSION_UUID: &str = "22222222-3333-4444-8555-666666666666";
    pub(crate) const SOCKET_SID: &str = "sid-xK9pQ2mN7vR4tL8w";

    pub(crate) fn tokens(access: &str, expires_at_unix_ms: i64) -> SessionTokens {
        SessionTokens {
            session_id: SESSION_UUID.into(),
            access_token: access.into(),
            refresh_token: Some("synthetic-refresh".into()),
            expires_at_unix_ms,
            refresh_expires_at_unix_ms: expires_at_unix_ms + 3_600_000,
        }
    }

    #[derive(Default)]
    pub(crate) struct RecordingStore {
        pub(crate) saved: StdMutex<Vec<String>>,
        pub(crate) cleared: AtomicU64,
        initial: StdMutex<Option<String>>,
    }

    impl RecordingStore {
        pub(crate) fn with_blob(blob: Option<String>) -> Arc<Self> {
            Arc::new(Self {
                initial: StdMutex::new(blob),
                ..Self::default()
            })
        }
    }

    impl DokkSessionStore for RecordingStore {
        fn load(&self) -> Option<String> {
            self.initial.lock().unwrap().clone()
        }
        fn save(&self, blob: String) {
            self.saved.lock().unwrap().push(blob);
        }
        fn clear(&self) {
            self.cleared.fetch_add(1, Ordering::SeqCst);
            *self.initial.lock().unwrap() = None;
        }
    }

    /// In-memory realtime double: broadcast events + recorded room calls.
    pub(crate) struct MockRealtime {
        events_tx: tokio::sync::broadcast::Sender<RealtimeEvent>,
        sid: StdMutex<Option<String>>,
        pub(crate) joins: StdMutex<Vec<String>>,
        pub(crate) leaves: StdMutex<Vec<String>>,
        pub(crate) rotations: AtomicU64,
        pub(crate) connects: AtomicU64,
        pub(crate) disconnects: AtomicU64,
    }

    impl MockRealtime {
        pub(crate) fn new(sid: Option<&str>) -> Arc<Self> {
            let (events_tx, _) = tokio::sync::broadcast::channel(REALTIME_CHANNEL_CAPACITY);
            Arc::new(Self {
                events_tx,
                sid: StdMutex::new(sid.map(str::to_string)),
                joins: StdMutex::new(Vec::new()),
                leaves: StdMutex::new(Vec::new()),
                rotations: AtomicU64::new(0),
                connects: AtomicU64::new(0),
                disconnects: AtomicU64::new(0),
            })
        }

        pub(crate) fn emit(&self, event: RealtimeEvent) {
            let _ = self.events_tx.send(event);
        }
    }

    // Manual async-trait desugaring (no async-trait dependency in dokk-core);
    // every double method completes synchronously, so `ready` futures suffice.
    impl RealtimeTransport for MockRealtime {
        fn connect<'a, 'b, 'c>(
            &'a self,
            _session: &'b SessionTokens,
        ) -> Pin<Box<dyn Future<Output = Result<(), OwuiError>> + Send + 'c>>
        where
            'a: 'c,
            'b: 'c,
            Self: 'c,
        {
            self.connects.fetch_add(1, Ordering::SeqCst);
            Box::pin(std::future::ready(Ok(())))
        }

        fn join_chat<'a, 'b, 'c>(
            &'a self,
            chat_id: &'b str,
        ) -> Pin<Box<dyn Future<Output = Result<(), OwuiError>> + Send + 'c>>
        where
            'a: 'c,
            'b: 'c,
            Self: 'c,
        {
            self.joins.lock().unwrap().push(chat_id.to_string());
            Box::pin(std::future::ready(Ok(())))
        }

        fn leave_chat<'a, 'b, 'c>(
            &'a self,
            chat_id: &'b str,
        ) -> Pin<Box<dyn Future<Output = Result<(), OwuiError>> + Send + 'c>>
        where
            'a: 'c,
            'b: 'c,
            Self: 'c,
        {
            self.leaves.lock().unwrap().push(chat_id.to_string());
            Box::pin(std::future::ready(Ok(())))
        }

        fn rotate_token<'a, 'b, 'c>(
            &'a self,
            _session: &'b SessionTokens,
        ) -> Pin<Box<dyn Future<Output = Result<(), OwuiError>> + Send + 'c>>
        where
            'a: 'c,
            'b: 'c,
            Self: 'c,
        {
            self.rotations.fetch_add(1, Ordering::SeqCst);
            Box::pin(std::future::ready(Ok(())))
        }

        fn disconnect<'a, 'c>(
            &'a self,
        ) -> Pin<Box<dyn Future<Output = Result<(), OwuiError>> + Send + 'c>>
        where
            'a: 'c,
            Self: 'c,
        {
            self.disconnects.fetch_add(1, Ordering::SeqCst);
            *self.sid.lock().unwrap() = None;
            Box::pin(std::future::ready(Ok(())))
        }

        fn events(&self) -> RealtimeEventReceiver {
            self.events_tx.subscribe()
        }
    }

    impl SessionRealtime for MockRealtime {
        fn socket_sid(&self) -> Option<String> {
            self.sid.lock().unwrap().clone()
        }
    }

    impl SessionState {
        pub(crate) fn test_controller(
            mock: Arc<MockTransport>,
            stored: Option<SessionTokens>,
            realtime: Arc<MockRealtime>,
            store: Arc<RecordingStore>,
        ) -> Arc<DokkController> {
            let inner = Arc::new(SessionInner {
                tokens: tokio::sync::Mutex::new(stored.clone()),
                http: mock.clone(),
                refresher: SessionRefresher::new(),
                store: Some(store),
                realtime,
            });
            let transport = Arc::new(SessionTransport {
                inner: Arc::clone(&inner),
                http: mock,
            });
            let auth = AuthSource::Session(stored.unwrap_or(SessionTokens {
                session_id: String::new(),
                access_token: String::new(),
                refresh_token: None,
                expires_at_unix_ms: 0,
                refresh_expires_at_unix_ms: 0,
            }));
            let controller = Arc::new(DokkController::with_transport(
                "https://rocket.test",
                transport,
                auth,
            ));
            let client = OwuiClient::new(
                "https://rocket.test",
                inner.http.clone(),
                AuthSource::Anonymous,
            )
            .unwrap();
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
            controller
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;
    use dokk_owui::{HttpMethod, MockTransport};
    use serde_json::json;
    use std::sync::atomic::Ordering;

    #[test]
    fn blob_round_trips_and_rejects_foreign_versions() {
        let t = tokens("synthetic-access", 1_000_000_000_000);
        let blob = session_to_blob(&t);
        assert_eq!(session_from_blob(&blob), Some(t));
        assert_eq!(session_from_blob("not json"), None);
        let future = json!({ "version": SESSION_BLOB_VERSION + 1, "tokens": {} }).to_string();
        assert_eq!(session_from_blob(&future), None);
    }

    #[tokio::test]
    async fn decorator_refreshes_expired_tokens_and_persists_once() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            "/api/v1/auths/sessions/refresh",
            200,
            json!({
                "session_id": SESSION_UUID,
                "token": "fresh-access",
                "expires_at": 4_000_000_000_i64,
                "refresh_token": "fresh-refresh",
                "refresh_expires_at": 4_000_003_600_i64
            }),
        );
        mock.canned_get("/api/v1/models", json!({ "data": [] }));
        let store = RecordingStore::with_blob(None);
        let realtime = MockRealtime::new(None);
        let expired = tokens("stale-access", 1);
        let c = SessionState::test_controller(
            mock.clone(),
            Some(expired),
            realtime.clone(),
            store.clone(),
        );
        // Two concurrent calls share one refresh (single-flight).
        let (a, b) = tokio::join!(c.list_models(), c.list_models());
        a.unwrap();
        b.unwrap();
        let refreshes = mock
            .calls()
            .iter()
            .filter(|call| call.path == "/api/v1/auths/sessions/refresh")
            .count();
        assert_eq!(refreshes, 1);
        let saved = store.saved.lock().unwrap();
        assert_eq!(saved.len(), 1);
        let persisted = session_from_blob(&saved[0]).unwrap();
        assert_eq!(persisted.access_token, "fresh-access");
    }

    #[tokio::test]
    async fn decorator_passes_non_session_auth_through_untouched() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_get("/api/v1/models", json!({ "data": [] }));
        let store = RecordingStore::with_blob(None);
        let c = SessionState::test_controller(
            mock.clone(),
            None,
            MockRealtime::new(None),
            store.clone(),
        );
        // No stored session: session-authed REST is NotConfigured, no wire call.
        let err = c.list_models().await.unwrap_err();
        assert_eq!(err, DokkError::NotConfigured);
        assert_eq!(mock.call_count(), 0);
        assert!(store.saved.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn constructor_loads_stored_blob_and_logout_clears_it() {
        let t = tokens("stored-access", i64::MAX / 2);
        let store = RecordingStore::with_blob(Some(session_to_blob(&t)));
        let mock = Arc::new(MockTransport::new());
        let c = SessionState::test_controller(
            mock,
            session_from_blob(&store.load().unwrap()),
            MockRealtime::new(None),
            store.clone(),
        );
        let session = c.current_session().await.unwrap();
        assert_eq!(session.session_id, SESSION_UUID);
        assert_eq!(session.expires_at_unix_ms, i64::MAX / 2);
        c.logout().await.unwrap();
        assert_eq!(store.cleared.load(Ordering::SeqCst), 1);
        assert_eq!(
            c.current_session().await.unwrap_err(),
            DokkError::NotConfigured
        );
    }

    #[tokio::test]
    async fn refresh_loop_adopts_fresh_tokens_and_rotates_connected_socket() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            "/api/v1/auths/sessions/refresh",
            200,
            json!({
                "session_id": SESSION_UUID,
                "token": "loop-access",
                "expires_at": 4_000_000_000_i64
            }),
        );
        let store = RecordingStore::with_blob(None);
        let realtime = MockRealtime::new(Some(SOCKET_SID));
        let c = SessionState::test_controller(
            mock,
            Some(tokens("stale", 1)),
            realtime.clone(),
            store.clone(),
        );
        let state = session_state(&c).unwrap();
        let runtime = state.ensure_runtime(&c).await.unwrap();
        state.start_refresh_loop(&runtime, Duration::from_millis(10));
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if realtime.rotations.load(Ordering::SeqCst) > 0 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("refresh loop must rotate the connected socket");
        assert_eq!(
            state.inner.current_tokens().await.unwrap().access_token,
            "loop-access"
        );
        assert!(!store.saved.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn dropping_the_controller_stops_the_loop_and_prunes_the_table() {
        let mock = Arc::new(MockTransport::new());
        let realtime = MockRealtime::new(Some(SOCKET_SID));
        let c = SessionState::test_controller(
            mock,
            Some(tokens("valid", i64::MAX / 2)),
            realtime.clone(),
            RecordingStore::with_blob(None),
        );
        let state = session_state(&c).unwrap();
        let key = state.key;
        let runtime = state.ensure_runtime(&c).await.unwrap();
        state.start_refresh_loop(&runtime, Duration::from_millis(10));
        drop(c);
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if realtime.disconnects.load(Ordering::SeqCst) > 0 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("loop must disconnect the socket after the controller dies");
        // Other tests' controllers share the process-wide table; only this
        // entry must be gone.
        assert!(!sessions().lock().unwrap().contains_key(&key));
    }
}
