use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use dokk_client::realtime::RealtimeEvent;
use dokk_client::MockTransport;
use serde_json::json;

use super::events::{DokkEventListener, DokkStreamEvent};
use super::mapping::map_event;
use super::subscription::DokkSubscription;
use crate::ffi::session::fixtures::{tokens, MockRealtime, RecordingStore, SOCKET_SID};
use crate::ffi::session::SessionState;
use crate::ffi::{DokkController, DokkError};

#[derive(Default)]
struct RecordingListener {
    events: StdMutex<Vec<DokkStreamEvent>>,
}

impl DokkEventListener for RecordingListener {
    fn on_event(&self, event: DokkStreamEvent) {
        self.events.lock().unwrap().push(event);
    }
}

fn delta(chat: &str, seq: i64) -> RealtimeEvent {
    RealtimeEvent::Delta {
        chat_id: chat.into(),
        message_id: "m-1".into(),
        delta: "He".into(),
        sequence: Some(seq),
    }
}

async fn wait_for(listener: &RecordingListener, count: usize) {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if listener.events.lock().unwrap().len() >= count {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("events must arrive");
}

#[test]
fn mapping_keeps_sequences_and_serializes_opaque_payloads() {
    let mapped = map_event(delta("c-1", 7));
    assert_eq!(
        mapped,
        DokkStreamEvent::Delta {
            chat_id: "c-1".into(),
            message_id: "m-1".into(),
            delta: "He".into(),
            sequence: Some(7),
        }
    );
    let done = map_event(RealtimeEvent::Done {
        chat_id: "c-1".into(),
        message_id: "m-1".into(),
        title: Some("T".into()),
        output: vec![json!({"type": "message"})],
        usage: Some(json!({"total_tokens": 3})),
    });
    let DokkStreamEvent::Done {
        output_json,
        usage_json,
        ..
    } = done
    else {
        panic!("done must map to Done");
    };
    assert_eq!(output_json, r#"[{"type":"message"}]"#);
    assert_eq!(usage_json.as_deref(), Some(r#"{"total_tokens":3}"#));
    let resync = map_event(RealtimeEvent::Resync {
        chat_id: "c-1".into(),
        message_id: "m-1".into(),
        last_sequence: Some(2),
        got_sequence: 5,
    });
    assert!(matches!(
        resync,
        DokkStreamEvent::Resync {
            last_sequence: Some(2),
            got_sequence: 5,
            ..
        }
    ));
}

#[tokio::test]
async fn subscribe_filters_by_chat_and_cancel_is_idempotent() {
    let realtime = MockRealtime::new(Some(SOCKET_SID));
    let c = SessionState::test_controller(
        Arc::new(MockTransport::new()),
        Some(tokens("synthetic-access", i64::MAX / 2)),
        realtime.clone(),
        RecordingStore::with_blob(None),
    );
    let listener = Arc::new(RecordingListener::default());
    let sub = c.subscribe("c-1".into(), listener.clone()).await.unwrap();
    assert_eq!(*realtime.joins.lock().unwrap(), vec!["c-1".to_string()]);
    realtime.emit(delta("c-2", 1));
    realtime.emit(delta("c-1", 1));
    realtime.emit(delta("c-1", 2));
    wait_for(&listener, 2).await;
    {
        let events = listener.events.lock().unwrap();
        assert_eq!(events.len(), 2, "other-chat events must not arrive");
        assert!(events.iter().all(|e| matches!(
            e,
            DokkStreamEvent::Delta { chat_id, .. } if chat_id == "c-1"
        )));
    }
    sub.cancel();
    sub.cancel(); // idempotent
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert_eq!(*realtime.leaves.lock().unwrap(), vec!["c-1".to_string()]);
    realtime.emit(delta("c-1", 3));
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert_eq!(
        listener.events.lock().unwrap().len(),
        2,
        "pump must be dead"
    );
}

#[tokio::test]
async fn subscribe_connects_when_disconnected() {
    let realtime = MockRealtime::new(None);
    let mock = Arc::new(MockTransport::new());
    mock.canned_raw(
        dokk_client::HttpMethod::Post,
        "/api/chat/completions",
        200,
        "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\ndata: [DONE]\n\n",
    );
    let c = SessionState::test_controller(
        mock.clone(),
        Some(tokens("synthetic-access", i64::MAX / 2)),
        realtime.clone(),
        RecordingStore::with_blob(None),
    );
    let listener = Arc::new(RecordingListener::default());
    let _sub = c.subscribe("c-1".into(), listener).await.unwrap();
    assert_eq!(realtime.connects.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn listener_can_cancel_from_inside_on_event_without_deadlock() {
    struct SelfCanceller {
        events: StdMutex<Vec<DokkStreamEvent>>,
        sub: StdMutex<Option<Arc<DokkSubscription>>>,
    }
    impl DokkEventListener for SelfCanceller {
        fn on_event(&self, event: DokkStreamEvent) {
            self.events.lock().unwrap().push(event);
            if let Some(sub) = self.sub.lock().unwrap().as_ref() {
                sub.cancel();
            }
        }
    }
    let realtime = MockRealtime::new(Some(SOCKET_SID));
    let c = SessionState::test_controller(
        Arc::new(MockTransport::new()),
        Some(tokens("synthetic-access", i64::MAX / 2)),
        realtime.clone(),
        RecordingStore::with_blob(None),
    );
    let listener = Arc::new(SelfCanceller {
        events: StdMutex::new(Vec::new()),
        sub: StdMutex::new(None),
    });
    let sub = c.subscribe("c-1".into(), listener.clone()).await.unwrap();
    *listener.sub.lock().unwrap() = Some(sub);
    realtime.emit(delta("c-1", 1));
    wait_for_generic(&listener.events, 1).await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    realtime.emit(delta("c-1", 2));
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert_eq!(listener.events.lock().unwrap().len(), 1);
}

async fn wait_for_generic(events: &StdMutex<Vec<DokkStreamEvent>>, count: usize) {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if events.lock().unwrap().len() >= count {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("event must arrive");
}

#[test]
fn legacy_controller_realtime_connect_reports_unimplemented() {
    let c = DokkController::new(String::new(), None);
    let DokkError::Unimplemented { hint } = c.realtime_connect().unwrap_err() else {
        panic!("legacy realtime_connect must stay Unimplemented");
    };
    assert!(hint.contains("realtime") && hint.contains("Lane 1.1") && hint.contains("Lane 1.4"));
}
