//! Lane 1.1 integration test: `SocketIoRealtime` against the pinned
//! python-socketio fixture (`tests/fixtures/realtime/server.py`,
//! python-socketio 5.16.2 + python-engineio 4.15.1 per
//! `scripts/requirements-dev.txt`, aiohttp host per the spike).
//!
//! **Env-gated, explicit skip.** The test SKIPS (prints why, passes) unless:
//! - `DOKK_REALTIME_IT=1`, and
//! - a python interpreter with the pinned deps is available:
//!   `DOKK_REALTIME_PYTHON` (default `python3`).
//!
//! Example:
//! ```sh
//! DOKK_REALTIME_IT=1 \
//! DOKK_REALTIME_PYTHON=/path/to/venv/bin/python \
//! cargo test -p dokk-client --features realtime --test realtime_fixture
//! ```
//!
//! Asserts the Dokk-owned contract surface end to end: CONNECT auth dict,
//! websocket-only upgrade with **no browser markers**, exact `events:chat`
//! join/leave payloads + boolean acks, `user-join` rotation + object ack,
//! envelope decoding with dup-skip / gap→Resync / internal suppression,
//! variant envelopes (typing, access:updated) surfacing verbatim,
//! heartbeat idle, server-side drop → reconnect with the **rotated** token
//! via `auth_with`, room **re-join** after reconnect, and post-reconnect
//! liveness. All tokens are synthetic (R9).

#![cfg(all(not(target_arch = "wasm32"), feature = "realtime"))]

use std::io::BufRead as _;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use dokk_client::auth::SessionTokens;
use dokk_client::realtime::{EventEnvelope, RealtimeEvent, RealtimeEventReceiver};
use dokk_client::socketio::SocketIoRealtime;
use dokk_client::{DokkClientError, RealtimeTransport as _};
use serde_json::{json, Value};

const ENABLE_ENV: &str = "DOKK_REALTIME_IT";
const PYTHON_ENV: &str = "DOKK_REALTIME_PYTHON";

/// Kill the fixture on drop, even when an assertion panics.
struct FixtureChild(Child);

impl Drop for FixtureChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn session(token: &str) -> SessionTokens {
    SessionTokens {
        session_id: "sess-fixture".into(),
        access_token: token.into(),
        refresh_token: None,
        expires_at_unix_ms: i64::MAX,
        refresh_expires_at_unix_ms: i64::MAX,
    }
}

/// Resolve the fixture interpreter, or print an explicit SKIP reason.
fn fixture_python() -> Option<String> {
    if std::env::var(ENABLE_ENV).ok().as_deref() != Some("1") {
        eprintln!("SKIP realtime fixture: set {ENABLE_ENV}=1 to run (env-gated by design)");
        return None;
    }
    let python = std::env::var(PYTHON_ENV).unwrap_or_else(|_| "python3".into());
    let probe = Command::new(&python)
        .args([
            "-c",
            "import socketio, engineio, aiohttp; \
             from importlib.metadata import version; \
             print(version('python-socketio'), version('python-engineio'))",
        ])
        .output();
    match probe {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            let mut versions = text.split_whitespace();
            if versions.next() == Some("5.16.2") && versions.next() == Some("4.15.1") {
                Some(python)
            } else {
                eprintln!(
                    "SKIP realtime fixture: need python-socketio==5.16.2 + \
                     python-engineio==4.15.1 (scripts/requirements-dev.txt), got: {}",
                    text.trim()
                );
                None
            }
        }
        _ => {
            eprintln!(
                "SKIP realtime fixture: `{python}` lacks socketio/engineio/aiohttp \
                 (pip install -r scripts/requirements-dev.txt aiohttp, or set {PYTHON_ENV})"
            );
            None
        }
    }
}

/// Spawn the fixture on an ephemeral port; return (child guard, base URL).
fn spawn_fixture(python: &str) -> (FixtureChild, String) {
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/realtime/server.py"
    );
    let mut child = Command::new(python)
        .arg(script)
        .args(["--port", "0"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn python fixture");
    let stdout = child.stdout.take().expect("fixture stdout piped");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        if std::io::BufReader::new(stdout).read_line(&mut line).is_ok() {
            let _ = tx.send(line);
        }
    });
    let line = rx
        .recv_timeout(Duration::from_secs(20))
        .expect("fixture did not print LISTENING within 20s");
    let port: u16 = line
        .trim()
        .strip_prefix("LISTENING ")
        .unwrap_or_else(|| panic!("unexpected fixture stdout: {line:?}"))
        .parse()
        .expect("fixture port parses");
    (FixtureChild(child), format!("http://127.0.0.1:{port}"))
}

async fn observations(base: &str) -> Value {
    reqwest::get(format!("{base}/__observations"))
        .await
        .expect("observations request")
        .json::<Value>()
        .await
        .expect("observations JSON")
}

/// Poll observations until `predicate` holds (or fail after `within`).
async fn wait_observation(
    base: &str,
    within: Duration,
    what: &str,
    predicate: impl Fn(&Value) -> bool,
) -> Value {
    let start = Instant::now();
    loop {
        let obs = observations(base).await;
        if predicate(&obs) {
            return obs;
        }
        assert!(
            start.elapsed() < within,
            "timed out waiting for {what}: {obs}"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

async fn next_event(events: &mut RealtimeEventReceiver) -> RealtimeEvent {
    tokio::time::timeout(Duration::from_secs(10), events.recv())
        .await
        .expect("realtime event within 10s")
        .expect("event channel open")
}

fn count_joins(obs: &Value, chat_id: &str) -> usize {
    obs["joins"]
        .as_array()
        .expect("joins array")
        .iter()
        .filter(|join| join["chat_id"] == chat_id)
        .count()
}

/// CONNECT auth dict, sid, websocket-only upgrade, no browser markers,
/// exact `events:chat` join payload.
async fn assert_connect_and_join(rt: &SocketIoRealtime, base: &str) -> String {
    rt.connect(&session("synthetic-token-a")).await.unwrap();
    let sid1 = rt.sid().expect("sid after connect");
    assert_ne!(sid1, "");

    let obs = observations(base).await;
    let connects = obs["connects"].as_array().unwrap();
    assert_eq!(connects.len(), 1);
    assert_eq!(connects[0]["auth"], json!({ "token": "synthetic-token-a" }));
    assert_eq!(connects[0]["browser_markers"], json!([]));
    let query = connects[0]["query"].as_str().unwrap();
    assert!(query.contains("EIO=4"), "{query}");
    assert!(query.contains("transport=websocket"), "{query}");
    // Websocket-only: every HTTP request is the upgrade GET, zero polling.
    for request in obs["http"].as_array().unwrap() {
        let path_qs = request["path_qs"].as_str().unwrap();
        assert!(path_qs.starts_with("/ws/socket.io/"), "{path_qs}");
        assert!(path_qs.contains("transport=websocket"), "{path_qs}");
        assert!(!path_qs.contains("transport=polling"), "{path_qs}");
        assert_eq!(request["upgrade"], "websocket");
    }

    rt.join_chat("chat-1").await.unwrap();
    let obs = observations(base).await;
    assert_eq!(
        obs["joins"][0],
        json!({ "chat_id": "chat-1", "data": { "type": "join" } })
    );
    sid1
}

/// Deltas, dup-skip, internal suppression, gap→Resync, snapshot, done.
async fn assert_scripted_sequence(rt: &SocketIoRealtime, events: &mut RealtimeEventReceiver) {
    rt.join_chat("chat-script").await.unwrap();
    assert_eq!(
        next_event(events).await,
        RealtimeEvent::Delta {
            chat_id: "chat-script".into(),
            message_id: "m1".into(),
            delta: "He".into(),
            sequence: Some(1),
        }
    );
    assert_eq!(
        next_event(events).await,
        RealtimeEvent::Delta {
            chat_id: "chat-script".into(),
            message_id: "m1".into(),
            delta: "llo".into(),
            sequence: Some(2),
        }
    );
    // The duplicate (seq 2) and the internal envelope produce nothing;
    // the gap (2 -> 5) surfaces Resync before the newer delta.
    assert_eq!(
        next_event(events).await,
        RealtimeEvent::Resync {
            chat_id: "chat-script".into(),
            message_id: "m1".into(),
            last_sequence: Some(2),
            got_sequence: 5,
        }
    );
    assert_eq!(
        next_event(events).await,
        RealtimeEvent::Delta {
            chat_id: "chat-script".into(),
            message_id: "m1".into(),
            delta: "GAP".into(),
            sequence: Some(5),
        }
    );
    assert!(matches!(
        next_event(events).await,
        RealtimeEvent::Snapshot {
            chat_id,
            message_id,
            sequence: Some(6),
            ..
        } if chat_id == "chat-script" && message_id == "m1"
    ));
    assert!(matches!(
        next_event(events).await,
        RealtimeEvent::Done {
            chat_id,
            title: Some(title),
            ..
        } if chat_id == "chat-script" && title == "Fixture Title"
    ));
    // Nothing else was buffered (dup + internal were suppressed).
    assert!(
        tokio::time::timeout(Duration::from_millis(300), events.recv())
            .await
            .is_err(),
        "duplicate/internal events must not surface"
    );
}

/// Variant envelopes (typing without `message_id`, access:updated without
/// ids) must surface verbatim as Unrecognized — regression for the
/// wire-verifier finding that required ids made `ingest()` drop them.
async fn assert_variant_envelopes(rt: &SocketIoRealtime, events: &mut RealtimeEventReceiver) {
    rt.join_chat("chat-variants").await.unwrap();
    let typing_wire = json!({
        "chat_id": "chat-variants",
        "user_id": "user-1",
        "user": { "id": "user-1", "name": "Synthetic" },
        "shared": true,
        "data": { "type": "typing", "data": { "typing": true } }
    });
    let typing: EventEnvelope = serde_json::from_value(typing_wire).unwrap();
    assert_eq!(
        next_event(events).await,
        RealtimeEvent::Unrecognized {
            envelope: typing.clone()
        }
    );
    assert_eq!(typing.message_id, None);
    let access_wire = json!({ "data": { "type": "access:updated" } });
    let access: EventEnvelope = serde_json::from_value(access_wire).unwrap();
    assert_eq!(
        next_event(events).await,
        RealtimeEvent::Unrecognized {
            envelope: access.clone()
        }
    );
    assert_eq!(access.chat_id, None);
    assert_eq!(access.message_id, None);
}

/// Rotation payload + object ack, then heartbeat idle keeps the sid.
async fn assert_rotation_and_heartbeat(rt: &SocketIoRealtime, base: &str, sid1: &str) {
    rt.rotate_token(&session("synthetic-token-b"))
        .await
        .unwrap();
    let obs = observations(base).await;
    assert_eq!(
        obs["rotations"][0],
        json!({ "auth": { "token": "synthetic-token-b" } })
    );
    // Fixture pings every 1s; idle across several pings.
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(rt.sid().as_deref(), Some(sid1));
}

/// Server-side drop → reconnect with the rotated token, rooms re-joined,
/// fresh join streams again.
async fn assert_reconnect_and_rejoin(
    rt: &SocketIoRealtime,
    base: &str,
    sid1: &str,
    events: &mut RealtimeEventReceiver,
) {
    rt.join_chat("chat-drop").await.unwrap();
    let obs = wait_observation(base, Duration::from_secs(20), "reconnect", |obs| {
        obs["connects"].as_array().unwrap().len() >= 2
    })
    .await;
    let connects = obs["connects"].as_array().unwrap();
    assert_eq!(
        connects[1]["auth"],
        json!({ "token": "synthetic-token-b" }),
        "auth_with must present the rotated token on reconnect"
    );
    assert_eq!(connects[1]["browser_markers"], json!([]));
    assert_ne!(connects[1]["sid"], sid1);
    // Rooms are per-sid: every joined chat must be re-joined after reconnect.
    let obs = wait_observation(base, Duration::from_secs(10), "re-join", |obs| {
        count_joins(obs, "chat-1") >= 2
            && count_joins(obs, "chat-script") >= 2
            && count_joins(obs, "chat-drop") >= 2
    })
    .await;
    assert_eq!(
        obs["http"].as_array().unwrap().len(),
        2,
        "one upgrade GET per connect"
    );
    let sid2 = rt.sid().expect("sid after reconnect");
    assert_ne!(sid2, sid1);

    // Post-reconnect liveness: a fresh join streams again.
    rt.join_chat("chat-2").await.unwrap();
    assert_eq!(
        next_event(events).await,
        RealtimeEvent::Delta {
            chat_id: "chat-2".into(),
            message_id: "m2".into(),
            delta: "back".into(),
            sequence: Some(1),
        }
    );
}

/// Leave payload, clean disconnect, rejected CONNECT → Auth.
async fn assert_leave_disconnect_and_rejection(rt: &SocketIoRealtime, base: &str) {
    rt.leave_chat("chat-1").await.unwrap();
    let obs = observations(base).await;
    assert_eq!(
        obs["leaves"][0],
        json!({ "chat_id": "chat-1", "data": { "type": "leave" } })
    );
    rt.disconnect().await.unwrap();
    assert_eq!(rt.sid(), None);
    wait_observation(base, Duration::from_secs(10), "server disconnect", |obs| {
        obs["disconnects"].as_u64().unwrap_or(0) >= 1
    })
    .await;

    // Rejected CONNECT maps to DokkClientError::Auth (rule 2).
    let refused = SocketIoRealtime::new(base).unwrap();
    let err = refused
        .connect(&session("synthetic-token-unaccepted"))
        .await
        .unwrap_err();
    assert!(matches!(err, DokkClientError::Auth(_)), "{err:?}");
    assert_eq!(refused.sid(), None);
}

#[tokio::test]
async fn realtime_contract_against_pinned_fixture() {
    let Some(python) = fixture_python() else {
        return; // explicit SKIP printed above
    };
    let (_fixture, base) = spawn_fixture(&python);

    let rt = SocketIoRealtime::new(&base).unwrap();
    let mut events = rt.events();

    let sid1 = assert_connect_and_join(&rt, &base).await;
    assert_scripted_sequence(&rt, &mut events).await;
    assert_variant_envelopes(&rt, &mut events).await;
    assert_rotation_and_heartbeat(&rt, &base, &sid1).await;
    assert_reconnect_and_rejoin(&rt, &base, &sid1, &mut events).await;
    assert_leave_disconnect_and_rejection(&rt, &base).await;
}
