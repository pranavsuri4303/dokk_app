//! Construction, stub, and native-engine tests.

use super::*;

#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
use std::time::Duration;

// -- construction / stub behavior ---------------------------------------

#[test]
fn new_validates_urls_and_debug_redacts() {
    assert!(SocketIoRealtime::new("ws://x.test").is_err());
    assert!(SocketIoRealtime::new("not a url").is_err());
    let rt = SocketIoRealtime::new("https://rocket.test:8443/").unwrap();
    let debug = format!("{rt:?}");
    assert!(debug.contains("rocket.test"), "{debug}");
    assert!(!debug.contains("synthetic"), "{debug}");
    assert_eq!(rt.sid(), None);
}

#[cfg(not(all(not(target_arch = "wasm32"), feature = "realtime")))]
#[tokio::test]
async fn stub_reports_not_implemented() {
    let rt = SocketIoRealtime::new("https://rocket.test:8443").unwrap();
    for err in [
        rt.connect(&session("synthetic-token")).await.unwrap_err(),
        rt.join_chat("c").await.unwrap_err(),
        rt.leave_chat("c").await.unwrap_err(),
        rt.rotate_token(&session("synthetic-token"))
            .await
            .unwrap_err(),
        rt.disconnect().await.unwrap_err(),
    ] {
        assert!(
            matches!(err, DokkClientError::NotImplemented(ref m) if m.contains("realtime")),
            "{err:?}"
        );
    }
    assert!(rt.events().try_recv().is_err());
}

#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
#[tokio::test]
async fn disconnected_operations_fail_cleanly() {
    let rt = SocketIoRealtime::new("https://rocket.test:8443").unwrap();
    assert!(matches!(
        rt.join_chat("c").await,
        Err(DokkClientError::Network(_))
    ));
    assert!(matches!(
        rt.leave_chat("c").await,
        Err(DokkClientError::Network(_))
    ));
    assert!(matches!(
        rt.rotate_token(&session("synthetic-token")).await,
        Err(DokkClientError::Network(_))
    ));
    // Disconnect without a connection is a no-op success.
    rt.disconnect().await.unwrap();
    assert_eq!(rt.sid(), None);
    assert!(rt.events().try_recv().is_err());
}

#[cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]
#[tokio::test]
async fn connect_refused_maps_to_auth_error() {
    // Nothing listens on this port: the engine must surface a network
    // error (not panic, not hang past the connect timeout).
    let rt = SocketIoRealtime::with_config(
        "http://127.0.0.1:1",
        SocketIoConfig {
            connect_timeout: Duration::from_millis(500),
            reconnection_attempts: Some(1),
            ..SocketIoConfig::default()
        },
    )
    .unwrap();
    let err = rt.connect(&session("synthetic-token")).await.unwrap_err();
    assert!(matches!(err, DokkClientError::Network(_)), "{err:?}");
    assert_eq!(rt.sid(), None);
}
