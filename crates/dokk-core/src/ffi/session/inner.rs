use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use dokk_client::auth::{SessionRefresher, SessionTokens};
use dokk_client::transport::{ByteStream, Transport, TransportRequest, TransportResponse};
use dokk_client::{AuthSource, DokkClientError, RealtimeTransport, SocketIoRealtime};

use super::store::{session_to_blob, DokkSessionStore};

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
    pub(crate) refresher: SessionRefresher,
    pub(crate) store: Option<Arc<dyn DokkSessionStore>>,
    pub(crate) realtime: Arc<dyn SessionRealtime>,
}

impl SessionInner {
    pub(crate) async fn current_tokens(&self) -> Option<SessionTokens> {
        self.tokens.lock().await.clone()
    }

    /// Fresh tokens for a request or rotation; single-flight refresh, then
    /// adopt (persist + socket rotation) when they changed.
    pub(crate) async fn fresh_tokens(&self) -> Result<SessionTokens, DokkClientError> {
        let current = self.current_tokens().await.ok_or_else(|| {
            DokkClientError::NotConfigured("PKCE session required — run dokk login".into())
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
    pub(crate) inner: Arc<SessionInner>,
    pub(crate) http: Arc<dyn Transport>,
}

impl SessionTransport {
    async fn prepare(&self, req: &mut TransportRequest) -> Result<(), DokkClientError> {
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
    ) -> Pin<
        Box<dyn Future<Output = Result<TransportResponse, DokkClientError>> + Send + 'async_trait>,
    >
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
    ) -> Pin<Box<dyn Future<Output = Result<ByteStream, DokkClientError>> + Send + 'async_trait>>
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
