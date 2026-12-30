//! Shared fixtures for the per-domain FFI tests (compiled only under `cfg(test)`).
//! All credentials here are synthetic — zero real secrets (R9).

use std::sync::Arc;

use dokk_client::auth::SessionTokens;
use dokk_client::{AuthSource, MockTransport};

use super::DokkController;

pub(crate) const CHAT_UUID: &str = "11111111-2222-4333-8444-555555555555";
pub(crate) const SESSION_UUID: &str = "22222222-3333-4444-8555-666666666666";

/// Controller with a synthetic, non-expiring PKCE session credential.
pub(crate) fn session_controller(mock: Arc<MockTransport>, session_id: &str) -> DokkController {
    DokkController::with_transport(
        "https://rocket.test",
        mock,
        AuthSource::Session(SessionTokens {
            session_id: session_id.into(),
            access_token: "access-token".into(),
            refresh_token: None,
            expires_at_unix_ms: i64::MAX,
            refresh_expires_at_unix_ms: i64::MAX,
        }),
    )
}

/// Controller with a synthetic REST-only API key credential.
pub(crate) fn api_key_controller(mock: Arc<MockTransport>) -> DokkController {
    DokkController::with_transport(
        "https://rocket.test",
        mock,
        AuthSource::ApiKey("sk-t".into()),
    )
}
