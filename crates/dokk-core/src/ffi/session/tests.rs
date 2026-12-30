use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use dokk_client::{HttpMethod, MockTransport};
use serde_json::json;

use super::super::DokkError;
use super::fixtures::*;
use super::state::{session_state, sessions, SessionState};
use super::store::{session_from_blob, session_to_blob, DokkSessionStore, SESSION_BLOB_VERSION};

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
    let c =
        SessionState::test_controller(mock.clone(), Some(expired), realtime.clone(), store.clone());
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
    let c =
        SessionState::test_controller(mock.clone(), None, MockRealtime::new(None), store.clone());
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
