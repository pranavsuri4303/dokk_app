//! Socket.IO realtime client — Lane 1.1 seam, currently an R6 stub.
//!
//! Spike verdict (`docs/spikes/socketio-client.md`, 2026-12-23): adopt
//! **`socketio-next =0.2.1`** (exact pin, rustls, live-verified against
//! python-socketio 5.16.2) behind [`crate::realtime::RealtimeTransport`].
//! The dependency and MSRV bump land via the integrator's dedicated
//! `chore/deps-socketio` PR **before** Lane 1.1 — deliberately not added in
//! Phase 0.3 (plan §3 0.3 amended accordingly).
//!
//! When implemented, the concrete client is native-only
//! (`#[cfg(not(target_arch = "wasm32"))]`, R7); this stub is
//! dependency-free and ungated so WASM builds keep compiling. Lane 1.1
//! owns: CONNECT auth + `auth_with` rotation, `user-join` in-place
//! rotation, `events:chat` boolean-ack join + re-join after reconnect,
//! envelope decoding, and sequence gap→resync.

use async_trait::async_trait;
use tokio::sync::broadcast;

use crate::auth::SessionTokens;
use crate::error::OwuiError;
use crate::realtime::{
    RealtimeEventReceiver, RealtimeTransport, REALTIME_CHANNEL_CAPACITY,
    REALTIME_NOT_IMPLEMENTED_HINT,
};

/// The future `socketio-next`-backed [`RealtimeTransport`] (stub).
#[derive(Debug, Default)]
pub struct SocketIoRealtime;

#[async_trait]
impl RealtimeTransport for SocketIoRealtime {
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
        // Channel with no sender: receivers immediately report closed.
        let (_tx, rx) = broadcast::channel(REALTIME_CHANNEL_CAPACITY);
        rx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn socketio_stub_reports_not_implemented_naming_lane_1_1() {
        let rt = SocketIoRealtime;
        let session = SessionTokens {
            session_id: "sess-1".into(),
            access_token: "at".into(),
            refresh_token: None,
            expires_at_unix_ms: i64::MAX,
            refresh_expires_at_unix_ms: i64::MAX,
        };
        for err in [
            rt.connect(&session).await.unwrap_err(),
            rt.join_chat("c").await.unwrap_err(),
            rt.leave_chat("c").await.unwrap_err(),
            rt.rotate_token(&session).await.unwrap_err(),
            rt.disconnect().await.unwrap_err(),
        ] {
            assert!(
                matches!(err, OwuiError::NotImplemented(ref m) if m.contains("Lane 1.1")),
                "{err:?}"
            );
        }
        assert!(rt.events().try_recv().is_err());
    }
}
