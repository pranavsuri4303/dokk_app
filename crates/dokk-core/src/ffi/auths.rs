//! Lane 1.4 auths surface: PKCE login over the existing `PkceFlow` (rule 2),
//! session metadata, logout. Tokens never cross `UniFFI` (R9) — persistence
//! rides the [`super::session::DokkSessionStore`] callback seam.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use dokk_client::auth::PkceFlow;

use super::session::{
    session_state, LoginSlot, SessionState, LOGIN_APPROVED, LOGIN_FAILED, LOGIN_NOT_STARTED,
    LOGIN_PENDING,
};
use super::{DokkController, DokkError};

/// Browser-callback wait bound, matching `dokk login` (cmd/login.rs).
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);

/// Session **metadata** — never access/refresh tokens (R9).
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct DokkSession {
    /// PKCE auth-session row id (NOT the completion wire `session_id`).
    pub session_id: String,
    /// Access-token expiry, Unix milliseconds.
    pub expires_at_unix_ms: i64,
    /// Refresh-token expiry, Unix milliseconds (`0` when unknown).
    pub refresh_expires_at_unix_ms: i64,
}

// Redacted like SessionTokens: the session id never reaches logs (R9).
impl std::fmt::Debug for DokkSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DokkSession")
            .field("session_id", &"<redacted>")
            .field("expires_at_unix_ms", &self.expires_at_unix_ms)
            .field(
                "refresh_expires_at_unix_ms",
                &self.refresh_expires_at_unix_ms,
            )
            .finish()
    }
}

/// PKCE flow state for the login UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DokkLoginState {
    /// No flow requested yet.
    NotStarted,
    /// Approval URL issued; waiting for the browser callback.
    Pending,
    /// Credentials exchanged and persisted.
    Approved,
    /// The flow failed (denied, timed out, or transport error).
    Failed,
}

/// What `login_prompt()` surfaces: the URL the user approves in their browser.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DokkLoginPrompt {
    /// `{base}/auth/sessions/{session_id}` — open in the system browser.
    pub approve_url: String,
    /// Flow state at surfacing time (always `Pending`).
    pub state: DokkLoginState,
}

pub(crate) fn map_session(tokens: &dokk_client::auth::SessionTokens) -> DokkSession {
    DokkSession {
        session_id: tokens.session_id.clone(),
        expires_at_unix_ms: tokens.expires_at_unix_ms,
        refresh_expires_at_unix_ms: tokens.refresh_expires_at_unix_ms,
    }
}

/// Spawn the PKCE flow once; the task adopts tokens + starts the refresh loop
/// on success so the session is live even before `await_login()` is polled.
fn start_login(state: &Arc<SessionState>, runtime: &tokio::runtime::Handle) {
    let mut slot = state.login_slot.lock().expect("login slot poisoned");
    if slot.is_some() {
        return;
    }
    let (url_tx, url_rx) = tokio::sync::oneshot::channel();
    let base = state.client.server_url().to_string();
    let transport = Arc::clone(&state.inner.http);
    let inner = Arc::clone(&state.inner);
    let loop_state = Arc::clone(state);
    let loop_runtime = runtime.clone();
    let handle = runtime.spawn(async move {
        let flow = PkceFlow::new(base, transport, LOGIN_TIMEOUT);
        let result = async {
            let pending = flow
                .start_with(move |url| {
                    let _ = url_tx.send(url.to_string());
                })
                .await?;
            inner.adopt(pending.tokens.clone()).await;
            loop_state.start_refresh_loop(&loop_runtime, super::session::REFRESH_TICK);
            Ok(pending)
        }
        .await;
        // Flip the phase here, not only in await_login(): polling-only
        // consumers (the SwiftUI sign-in flow) must observe completion.
        match &result {
            Ok(_) => loop_state
                .login_phase
                .store(LOGIN_APPROVED, Ordering::SeqCst),
            Err(_) => loop_state.login_phase.store(LOGIN_FAILED, Ordering::SeqCst),
        }
        result
    });
    state.login_phase.store(LOGIN_PENDING, Ordering::SeqCst);
    *slot = Some(LoginSlot {
        url_rx: Some(url_rx),
        approve_url: None,
        handle: Some(handle),
    });
}

#[uniffi::export]
impl DokkController {
    /// Request the PKCE login flow (rule 2). Sync kick-off: `login_prompt()`
    /// starts the flow and surfaces the approval URL; `await_login()`
    /// completes it. Legacy API-key controllers report `Unimplemented` —
    /// sessions require the `withSession` constructor.
    ///
    /// # Errors
    ///
    /// [`DokkError::Unimplemented`] on controllers without session support.
    pub fn login(&self) -> Result<(), DokkError> {
        let state = session_state(self).ok_or_else(|| DokkError::Unimplemented {
            hint: "auths: session FFI (login, session store, refresh) implemented by Lane 1.4 — construct with DokkController.withSession".into(),
        })?;
        state.login_phase.store(LOGIN_PENDING, Ordering::SeqCst);
        Ok(())
    }

    /// The approval URL for the pending login (starts the flow if needed).
    ///
    /// # Errors
    ///
    /// `Unimplemented` without session support; `Auth` when the flow failed
    /// before issuing a URL (details via `await_login`).
    ///
    /// # Panics
    ///
    /// Only if another thread panicked while holding the login-slot lock.
    pub async fn login_prompt(&self) -> Result<DokkLoginPrompt, DokkError> {
        let state = session_state(self).ok_or_else(|| DokkError::Unimplemented {
            hint: "auths: session FFI (login, session store, refresh) implemented by Lane 1.4 — construct with DokkController.withSession".into(),
        })?;
        let runtime = state.ensure_runtime(self).await?;
        start_login(&state, &runtime);
        // Take the receiver under the lock, then await unlocked: the flow
        // task must never deadlock on a guard we hold.
        let pending_rx = {
            let mut slot = state.login_slot.lock().expect("login slot poisoned");
            let entry = slot.as_mut().ok_or(DokkError::Auth)?;
            match entry.approve_url.clone() {
                Some(url) => Ok(url),
                None => Err(entry.url_rx.take().ok_or(DokkError::Auth)?),
            }
        };
        let url = match pending_rx {
            Ok(url) => url,
            Err(rx) => {
                let url = rx.await.map_err(|_| DokkError::Auth)?;
                state
                    .login_slot
                    .lock()
                    .expect("login slot poisoned")
                    .as_mut()
                    .ok_or(DokkError::Auth)?
                    .approve_url = Some(url.clone());
                url
            }
        };
        Ok(DokkLoginPrompt {
            approve_url: url,
            state: DokkLoginState::Pending,
        })
    }

    /// Wait for the browser approval + code exchange; returns session
    /// metadata and leaves the shared refresh loop running.
    ///
    /// # Errors
    ///
    /// `Unimplemented` without session support; `Auth` on denial/timeout;
    /// transport errors from the request/exchange steps.
    ///
    /// # Panics
    ///
    /// Only if another thread panicked while holding the login-slot lock.
    pub async fn await_login(&self) -> Result<DokkSession, DokkError> {
        let state = session_state(self).ok_or_else(|| DokkError::Unimplemented {
            hint: "auths: session FFI (login, session store, refresh) implemented by Lane 1.4 — construct with DokkController.withSession".into(),
        })?;
        let runtime = state.ensure_runtime(self).await?;
        start_login(&state, &runtime);
        let handle = state
            .login_slot
            .lock()
            .expect("login slot poisoned")
            .as_mut()
            .and_then(|entry| entry.handle.take());
        let Some(handle) = handle else {
            // Already awaited: report the adopted session (or the failure).
            return self.current_session().await;
        };
        match handle.await.map_err(|_| DokkError::Network)? {
            Ok(pending) => {
                state.login_phase.store(LOGIN_APPROVED, Ordering::SeqCst);
                Ok(map_session(&pending.tokens))
            }
            Err(err) => {
                state.login_phase.store(LOGIN_FAILED, Ordering::SeqCst);
                Err(DokkError::from(err))
            }
        }
    }

    /// Current login flow state (sync, lock-free read).
    #[must_use]
    pub fn login_state(&self) -> DokkLoginState {
        let Some(state) = session_state(self) else {
            return DokkLoginState::NotStarted;
        };
        match state.login_phase.load(Ordering::SeqCst) {
            LOGIN_PENDING => DokkLoginState::Pending,
            LOGIN_APPROVED => DokkLoginState::Approved,
            LOGIN_FAILED => DokkLoginState::Failed,
            _ => DokkLoginState::NotStarted,
        }
    }

    /// Metadata of the live session, if any (never tokens).
    ///
    /// # Errors
    ///
    /// [`DokkError::NotConfigured`] when no session is stored.
    pub async fn current_session(&self) -> Result<DokkSession, DokkError> {
        let state = session_state(self).ok_or(DokkError::NotConfigured)?;
        let tokens = state
            .inner
            .current_tokens()
            .await
            .ok_or(DokkError::NotConfigured)?;
        Ok(map_session(&tokens))
    }

    /// Drop the session: clear the store, stop refresh, disconnect the socket,
    /// and cancel every subscription.
    ///
    /// # Errors
    ///
    /// [`DokkError::NotConfigured`] on controllers without session support.
    ///
    /// # Panics
    ///
    /// Only if another thread panicked while holding the login-slot lock.
    pub async fn logout(&self) -> Result<(), DokkError> {
        let state = session_state(self).ok_or(DokkError::NotConfigured)?;
        state.abort_refresh_loop();
        state.shutdown().await;
        *state.inner.tokens.lock().await = None;
        if let Some(store) = &state.inner.store {
            store.clear();
        }
        state.login_phase.store(LOGIN_NOT_STARTED, Ordering::SeqCst);
        *state.login_slot.lock().expect("login slot poisoned") = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::session::fixtures::{
        tokens, MockRealtime, RecordingStore, SESSION_UUID, SOCKET_SID,
    };
    use crate::ffi::session::{session_from_blob, session_to_blob, SessionState};
    use dokk_client::{HttpMethod, MockTransport};
    use serde_json::json;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    #[test]
    fn legacy_controller_login_reports_unimplemented_naming_the_lane() {
        let c = DokkController::new(String::new(), None);
        let DokkError::Unimplemented { hint } = c.login().unwrap_err() else {
            panic!("login on a legacy controller must stay Unimplemented");
        };
        assert!(hint.contains("auths") && hint.contains("Lane 1.4"));
    }

    #[tokio::test]
    async fn login_flow_surfaces_url_exchanges_and_persists() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            "/api/v1/auths/sessions/requests",
            200,
            json!({ "session_id": SESSION_UUID }),
        );
        mock.canned(
            HttpMethod::Post,
            "/api/v1/auths/sessions/exchange",
            200,
            json!({
                "session_id": SESSION_UUID,
                "token": "synthetic-access",
                "token_type": "Bearer",
                "expires_at": 4_000_000_000_i64,
                "refresh_token": "synthetic-refresh",
                "refresh_expires_at": 4_000_003_600_i64
            }),
        );
        let store = RecordingStore::with_blob(None);
        let c = SessionState::test_controller(
            mock.clone(),
            None,
            MockRealtime::new(None),
            store.clone(),
        );
        c.login().unwrap();
        assert_eq!(c.login_state(), DokkLoginState::Pending);
        let prompt = c.login_prompt().await.unwrap();
        assert_eq!(
            prompt.approve_url,
            format!("https://rocket.test/auth/sessions/{SESSION_UUID}")
        );
        assert_eq!(prompt.state, DokkLoginState::Pending);
        // Repeat surfacing is cached, not a second flow.
        assert_eq!(c.login_prompt().await.unwrap(), prompt);

        // Drive the loopback callback exactly like the browser would.
        let (_, body) = mock.last_body().unwrap();
        let body = body.unwrap();
        let redirect_uri = body["redirect_uri"].as_str().unwrap();
        let state_param = body["state"].as_str().unwrap();
        let addr = redirect_uri
            .trim_start_matches("http://")
            .split('/')
            .next()
            .unwrap();
        let mut socket = tokio::net::TcpStream::connect(addr).await.unwrap();
        socket
            .write_all(
                format!("GET /callback?code=synthetic-code&state={state_param} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
                    .as_bytes(),
            )
            .await
            .unwrap();
        let mut response = Vec::new();
        socket.read_to_end(&mut response).await.unwrap();
        assert!(String::from_utf8_lossy(&response).starts_with("HTTP/1.1 200"));

        // Polling-only consumers observe completion without await_login().
        for _ in 0..100 {
            if c.login_state() == DokkLoginState::Approved {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(c.login_state(), DokkLoginState::Approved);

        let session = c.await_login().await.unwrap();
        assert_eq!(session.session_id, SESSION_UUID);
        assert_eq!(session.expires_at_unix_ms, 4_000_000_000_000);
        assert_eq!(session.refresh_expires_at_unix_ms, 4_000_003_600_000);
        assert_eq!(c.login_state(), DokkLoginState::Approved);
        // Persisted via the store seam; tokens never ride in the record.
        let saved = store.saved.lock().unwrap();
        let persisted = session_from_blob(saved.last().unwrap()).unwrap();
        assert_eq!(persisted.access_token, "synthetic-access");
        let record_dbg = format!("{session:?}");
        assert!(!record_dbg.contains(SESSION_UUID));
        assert!(!record_dbg.contains("synthetic-access"));
        // Exchange body carried the vendor quad (rule 2 wire shape).
        let (_, exchange) = mock.last_body().unwrap();
        let exchange = exchange.unwrap();
        assert_eq!(exchange["session_id"], SESSION_UUID);
        assert_eq!(exchange["code"], "synthetic-code");
        assert_eq!(exchange["redirect_uri"], redirect_uri);
        assert!(exchange["code_verifier"].as_str().unwrap().len() >= 43);
    }

    #[tokio::test]
    async fn logout_clears_store_tokens_and_disconnects() {
        let store = RecordingStore::with_blob(Some(session_to_blob(&tokens(
            "synthetic-access",
            i64::MAX / 2,
        ))));
        let realtime = MockRealtime::new(Some(SOCKET_SID));
        let c = SessionState::test_controller(
            Arc::new(MockTransport::new()),
            Some(tokens("synthetic-access", i64::MAX / 2)),
            realtime.clone(),
            store.clone(),
        );
        c.logout().await.unwrap();
        assert_eq!(store.cleared.load(Ordering::SeqCst), 1);
        assert_eq!(realtime.disconnects.load(Ordering::SeqCst), 1);
        assert_eq!(c.login_state(), DokkLoginState::NotStarted);
        assert_eq!(
            c.current_session().await.unwrap_err(),
            DokkError::NotConfigured
        );
    }
}
