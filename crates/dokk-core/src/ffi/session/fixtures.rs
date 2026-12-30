//! Synthetic session fixtures shared by the Lane 1.4 domain tests (R9).

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex as StdMutex, OnceLock};

use dokk_client::auth::{SessionRefresher, SessionTokens};
use dokk_client::realtime::{RealtimeEvent, RealtimeEventReceiver, REALTIME_CHANNEL_CAPACITY};
use dokk_client::{AuthSource, DokkClient, DokkClientError, MockTransport, RealtimeTransport};

use super::super::DokkController;
use super::inner::{SessionInner, SessionRealtime, SessionTransport};
use super::state::{register, SessionState};
use super::store::{DokkSessionStore, LOGIN_NOT_STARTED};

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
    ) -> Pin<Box<dyn Future<Output = Result<(), DokkClientError>> + Send + 'c>>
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
    ) -> Pin<Box<dyn Future<Output = Result<(), DokkClientError>> + Send + 'c>>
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
    ) -> Pin<Box<dyn Future<Output = Result<(), DokkClientError>> + Send + 'c>>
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
    ) -> Pin<Box<dyn Future<Output = Result<(), DokkClientError>> + Send + 'c>>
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
    ) -> Pin<Box<dyn Future<Output = Result<(), DokkClientError>> + Send + 'c>>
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
        let client = DokkClient::new(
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
