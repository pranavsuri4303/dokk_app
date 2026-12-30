//! Owned-server account sign-in: `POST /api/v1/auths/signin` (email +
//! password), adopting tokens through the same session path PKCE success uses.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use dokk_client::auth::{signin, SignInOutcome};

use super::auths::{map_session, DokkSession};
use super::session::{session_state, LOGIN_APPROVED, LOGIN_FAILED};
use super::{DokkController, DokkError};

#[uniffi::export]
impl DokkController {
    /// Sign in with an email + password (owned-server account). Adopts the
    /// returned tokens through the same session path PKCE success uses —
    /// persisted via the store, refresh loop started, login marked approved —
    /// so `listChats` / `listModels` / streaming work immediately.
    ///
    /// # Errors
    ///
    /// `Unimplemented` without session support; `Auth` on rejected credentials
    /// (HTTP 401); other non-2xx as [`DokkError::Server`].
    ///
    /// # Panics
    ///
    /// Only if another thread panicked while holding a session lock.
    pub async fn sign_in(&self, email: String, password: String) -> Result<DokkSession, DokkError> {
        let state = session_state(self).ok_or_else(|| DokkError::Unimplemented {
            hint: "auths: session FFI (sign_in, session store, refresh) implemented by Lane 1.4 — construct with DokkController.withSession".into(),
        })?;
        let runtime = state.ensure_runtime(self).await?;
        let transport = Arc::clone(&state.inner.http);
        let inner = Arc::clone(&state.inner);
        let loop_state = Arc::clone(&state);
        let loop_runtime = runtime.clone();

        let outcome: SignInOutcome = runtime
            .spawn(async move {
                let result: Result<SignInOutcome, DokkError> = async {
                    let outcome = signin(transport.as_ref(), &email, &password)
                        .await
                        .map_err(DokkError::from)?;
                    inner.adopt(outcome.tokens.clone()).await;
                    loop_state.start_refresh_loop(&loop_runtime, super::session::REFRESH_TICK);
                    Ok(outcome)
                }
                .await;
                // Flip the phase so polling-only consumers observe completion.
                match &result {
                    Ok(_) => loop_state
                        .login_phase
                        .store(LOGIN_APPROVED, Ordering::SeqCst),
                    Err(_) => loop_state.login_phase.store(LOGIN_FAILED, Ordering::SeqCst),
                }
                result
            })
            .await
            .map_err(|_| DokkError::Network)??;

        Ok(map_session(&outcome.tokens))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::auths::DokkLoginState;
    use crate::ffi::session::fixtures::{MockRealtime, RecordingStore};
    use crate::ffi::session::{session_from_blob, SessionState};
    use dokk_client::{HttpMethod, MockTransport};
    use serde_json::json;

    #[tokio::test]
    async fn sign_in_adopts_tokens_persists_and_marks_approved() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            "/api/v1/auths/signin",
            200,
            json!({
                "token": "synthetic-access",
                "token_type": "Bearer",
                "refresh_token": "synthetic-refresh",
                "expires_at": 4_000_000_000_i64,
                "refresh_expires_at": 4_000_003_600_i64,
                "id": "user-1",
                "email": "pranav@gmail.com",
                "name": "Pranav",
                "role": "admin",
                "profile_image_url": null
            }),
        );
        let store = RecordingStore::with_blob(None);
        let c = SessionState::test_controller(
            mock.clone(),
            None,
            MockRealtime::new(None),
            store.clone(),
        );
        let session = c
            .sign_in("pranav@gmail.com".into(), "hunter2".into())
            .await
            .unwrap();
        assert_eq!(session.expires_at_unix_ms, 4_000_000_000_000);
        assert_eq!(session.refresh_expires_at_unix_ms, 4_000_003_600_000);
        assert_eq!(c.login_state(), DokkLoginState::Approved);

        let saved = store.saved.lock().unwrap();
        let persisted = session_from_blob(saved.last().unwrap()).unwrap();
        assert_eq!(persisted.access_token, "synthetic-access");
        assert_eq!(
            persisted.refresh_token.as_deref(),
            Some("synthetic-refresh")
        );
        let record_dbg = format!("{session:?}");
        assert!(!record_dbg.contains("synthetic-access"));

        let (_, body) = mock.last_body().unwrap();
        let body = body.unwrap();
        assert_eq!(body["email"], "pranav@gmail.com");
        assert_eq!(body["password"], "hunter2");
        assert_eq!(body.as_object().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn sign_in_wrong_password_maps_401_to_auth() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            "/api/v1/auths/signin",
            401,
            json!({ "detail": "Invalid email or password." }),
        );
        let c = SessionState::test_controller(
            mock,
            None,
            MockRealtime::new(None),
            RecordingStore::with_blob(None),
        );
        let err = c
            .sign_in("pranav@gmail.com".into(), "wrong".into())
            .await
            .unwrap_err();
        // Coarse rule in ffi/error.rs: HTTP 401 maps to DokkError::Auth.
        assert_eq!(err, DokkError::Auth);
        assert_eq!(c.login_state(), DokkLoginState::Failed);
    }

    #[tokio::test]
    async fn sign_in_on_legacy_controller_reports_unimplemented() {
        let c = DokkController::new(String::new(), None);
        let DokkError::Unimplemented { hint } =
            c.sign_in("a@b.c".into(), "pw".into()).await.unwrap_err()
        else {
            panic!("sign_in on a legacy controller must stay Unimplemented");
        };
        assert!(hint.contains("auths") && hint.contains("Lane 1.4"));
    }
}
