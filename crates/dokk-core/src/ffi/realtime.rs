//! Lane 1.4 realtime FFI: `subscribe(chat_id, listener)` over the Lane 1.1
//! socket.io engine, flat `DokkStreamEvent` mapping, idempotent cancellation.
//!
//! Callbacks are sync `UniFFI` foreign traits (`Sendable`, off-main); the pump
//! invokes them from a tokio task reading the broadcast, never while holding
//! a Rust lock (packaging spike §3). Wire envelopes never cross (P2/R5):
//! opaque vendor payloads ride as JSON strings.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use dokk_owui::realtime::RealtimeEvent;
use dokk_owui::OwuiError;

use super::session::{session_state, SessionState, Subscription};
use super::{DokkController, DokkError};

/// One server → client stream event, flat for Swift. `sequence` is the vendor
/// monotonic counter where the audited shapes carry it; `Resync` marks a
/// gap (or pump overflow, `got_sequence: 0`) → re-fetch the chat over REST.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum DokkStreamEvent {
    /// Incremental assistant text.
    Delta {
        /// Chat the delta belongs to.
        chat_id: String,
        /// Assistant message being streamed.
        message_id: String,
        /// Text delta (may be empty).
        delta: String,
        /// Vendor sequence, when present.
        sequence: Option<i64>,
    },
    /// Incremental reasoning text.
    ReasoningDelta {
        /// Chat the delta belongs to.
        chat_id: String,
        /// Assistant message being streamed.
        message_id: String,
        /// Reasoning text delta.
        delta: String,
        /// Vendor sequence, when present.
        sequence: Option<i64>,
    },
    /// Output snapshot (`chat:completion`); OR items as JSON.
    Snapshot {
        /// Chat the snapshot belongs to.
        chat_id: String,
        /// Assistant message being streamed.
        message_id: String,
        /// OR-style output items, JSON array text.
        output_json: String,
        /// Vendor sequence, when present.
        sequence: Option<i64>,
    },
    /// Incremental tool-call arguments (JSON fragments).
    ToolArgsDelta {
        /// Chat the delta belongs to.
        chat_id: String,
        /// Assistant message being streamed.
        message_id: String,
        /// The `function_call` output item id.
        item_id: String,
        /// Argument-text delta.
        delta: String,
        /// Vendor sequence, when present.
        sequence: Option<i64>,
    },
    /// A tool/subagent output item (`response.output_item.added/done`).
    ToolItem {
        /// Chat the item belongs to.
        chat_id: String,
        /// Assistant message the item belongs to.
        message_id: String,
        /// The output item payload, JSON text.
        item_json: String,
        /// `true` for `.done`, `false` for `.added`.
        completed: bool,
    },
    /// A RAG/knowledge citation.
    Source {
        /// Chat the citation belongs to.
        chat_id: String,
        /// Message the citation belongs to.
        message_id: String,
        /// Citation payload, JSON text.
        source_json: String,
    },
    /// Server status update.
    Status {
        /// Chat the status belongs to.
        chat_id: String,
        /// Message the status belongs to.
        message_id: String,
        /// Status payload, JSON text.
        status_json: String,
    },
    /// Streaming finished.
    Done {
        /// Chat that finished.
        chat_id: String,
        /// Completed assistant message.
        message_id: String,
        /// Server-generated title, when present.
        title: Option<String>,
        /// Final OR-style output items, JSON array text.
        output_json: String,
        /// Usage payload, JSON text, when present.
        usage_json: Option<String>,
    },
    /// Server-reported stream error.
    Error {
        /// Chat the error belongs to.
        chat_id: String,
        /// Message the error belongs to.
        message_id: String,
        /// Error description.
        message: String,
    },
    /// Chat title update.
    Title {
        /// Chat whose title changed.
        chat_id: String,
        /// New title.
        title: String,
    },
    /// Re-fetch the chat over REST (sequence gap or pump overflow).
    Resync {
        /// Chat whose stream needs a re-fetch.
        chat_id: String,
        /// Gapped message (empty on pump overflow).
        message_id: String,
        /// Last sequence applied before the gap.
        last_sequence: Option<i64>,
        /// The sequence that exposed the gap (`0` = pump overflow marker).
        got_sequence: i64,
    },
    /// An envelope this client does not decode yet, verbatim JSON (rule 4).
    Unrecognized {
        /// The raw envelope, JSON text.
        envelope_json: String,
    },
}

/// Sync event sink implemented in Swift (`UniFFI` 0.33 callbacks are `Sendable`
/// and arrive off-main). Never invoked while a Rust lock is held.
// `with_foreign`: Arc-shareable foreign impls (legacy `callback_interface`
// is Box-only in 0.33); sync methods avoid the async codegen bug (#2929).
#[uniffi::export(with_foreign)]
pub trait DokkEventListener: Send + Sync {
    /// Deliver one stream event. Must not block; hop to the main actor in
    /// the consumer, not here.
    fn on_event(&self, event: DokkStreamEvent);
}

fn json_text(value: &serde_json::Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// Flat mapping; wire envelopes stay in `dokk-owui` (P2).
// Mechanical 1:1 arms stay compact; only the JSON-payload arms do work.
#[rustfmt::skip]
pub(crate) fn map_event(event: RealtimeEvent) -> DokkStreamEvent {
    match event {
        RealtimeEvent::Delta { chat_id, message_id, delta, sequence } =>
            DokkStreamEvent::Delta { chat_id, message_id, delta, sequence },
        RealtimeEvent::ReasoningDelta { chat_id, message_id, delta, sequence } =>
            DokkStreamEvent::ReasoningDelta { chat_id, message_id, delta, sequence },
        RealtimeEvent::ToolArgsDelta { chat_id, message_id, item_id, delta, sequence } =>
            DokkStreamEvent::ToolArgsDelta { chat_id, message_id, item_id, delta, sequence },
        RealtimeEvent::Error { chat_id, message_id, message } =>
            DokkStreamEvent::Error { chat_id, message_id, message },
        RealtimeEvent::Title { chat_id, title } => DokkStreamEvent::Title { chat_id, title },
        RealtimeEvent::Resync { chat_id, message_id, last_sequence, got_sequence } =>
            DokkStreamEvent::Resync { chat_id, message_id, last_sequence, got_sequence },
        RealtimeEvent::Snapshot { chat_id, message_id, output, sequence } =>
            DokkStreamEvent::Snapshot {
                chat_id, message_id,
                output_json: json_text(&serde_json::Value::Array(output)),
                sequence,
            },
        RealtimeEvent::ToolItem { chat_id, message_id, item, completed } =>
            DokkStreamEvent::ToolItem {
                chat_id, message_id, item_json: json_text(&item), completed,
            },
        RealtimeEvent::Source { chat_id, message_id, source } =>
            DokkStreamEvent::Source { chat_id, message_id, source_json: json_text(&source) },
        RealtimeEvent::Status { chat_id, message_id, status } =>
            DokkStreamEvent::Status { chat_id, message_id, status_json: json_text(&status) },
        RealtimeEvent::Done { chat_id, message_id, title, output, usage } =>
            DokkStreamEvent::Done {
                chat_id, message_id, title,
                output_json: json_text(&serde_json::Value::Array(output)),
                usage_json: usage.map(|u| json_text(&u)),
            },
        RealtimeEvent::Unrecognized { envelope } => DokkStreamEvent::Unrecognized {
            envelope_json: serde_json::to_string(&envelope).unwrap_or_default(),
        },
    }
}

/// Chat attribution for subscription filtering; `None` = global notice.
fn event_chat_id(event: &RealtimeEvent) -> Option<&str> {
    match event {
        RealtimeEvent::Delta { chat_id, .. }
        | RealtimeEvent::ReasoningDelta { chat_id, .. }
        | RealtimeEvent::Snapshot { chat_id, .. }
        | RealtimeEvent::ToolArgsDelta { chat_id, .. }
        | RealtimeEvent::ToolItem { chat_id, .. }
        | RealtimeEvent::Source { chat_id, .. }
        | RealtimeEvent::Status { chat_id, .. }
        | RealtimeEvent::Done { chat_id, .. }
        | RealtimeEvent::Error { chat_id, .. }
        | RealtimeEvent::Title { chat_id, .. }
        | RealtimeEvent::Resync { chat_id, .. } => Some(chat_id),
        RealtimeEvent::Unrecognized { envelope } => envelope.chat_id.as_deref(),
    }
}

/// Subscribe handle. `cancel()` is idempotent and non-blocking; dropping the
/// handle cancels too, so a released Swift stream never leaks a room.
#[derive(uniffi::Object)]
pub struct DokkSubscription {
    state: Arc<SessionState>,
    id: u64,
}

#[uniffi::export]
impl DokkSubscription {
    /// Stop the pump and leave the chat room. Safe to call repeatedly and
    /// from inside `on_event` (no lock is held across the callback).
    ///
    /// # Panics
    ///
    /// Only if another thread panicked while holding the subscription table.
    pub fn cancel(&self) {
        let entry = self
            .state
            .subscriptions
            .lock()
            .expect("subscription table poisoned")
            .remove(&self.id);
        if let Some(entry) = entry {
            entry.handle.abort();
            let inner = Arc::clone(&self.state.inner);
            if let Some(runtime) = self.state.runtime.get() {
                runtime.spawn(async move {
                    let _ = inner.realtime.leave_chat(&entry.chat_id).await;
                });
            }
        }
    }
}

impl Drop for DokkSubscription {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn legacy_unimplemented() -> DokkError {
    DokkError::Unimplemented {
        hint: "realtime: socket.io engine by Lane 1.1; FFI streaming by Lane 1.4 — construct with DokkController.withSession".into(),
    }
}

#[uniffi::export]
impl DokkController {
    /// Connect the socket.io transport with fresh session tokens (rule 2).
    /// Sync kick-off on the core runtime; connect/join errors surface on
    /// `subscribe`. Legacy API-key controllers report `Unimplemented`.
    ///
    /// # Errors
    ///
    /// [`DokkError::Unimplemented`] on controllers without session support.
    pub fn realtime_connect(&self) -> Result<(), DokkError> {
        let state = session_state(self).ok_or_else(legacy_unimplemented)?;
        if let Some(runtime) = state.runtime.get() {
            let inner = Arc::clone(&state.inner);
            runtime.spawn(async move {
                let Ok(tokens) = inner.fresh_tokens().await else {
                    return;
                };
                if inner.realtime.socket_sid().is_none() {
                    let _ = inner.realtime.connect(&tokens).await;
                }
            });
        }
        Ok(())
    }

    /// Join a chat's event room and stream its events to `listener` until
    /// the returned handle is cancelled. Connects the socket first when
    /// needed; the real socket.io `sid` then rides completions (rule 3).
    ///
    /// # Errors
    ///
    /// `Unimplemented` without session support; `NotConfigured` without a
    /// session; `Auth`/`Network` when connect or the room join is refused.
    ///
    /// # Panics
    ///
    /// Only if another thread panicked while holding the subscription table.
    pub async fn subscribe(
        &self,
        chat_id: String,
        listener: Arc<dyn DokkEventListener>,
    ) -> Result<Arc<DokkSubscription>, DokkError> {
        let state = session_state(self).ok_or_else(legacy_unimplemented)?;
        let runtime = state.ensure_runtime(self).await?;
        state.ensure_refresh_loop(self).await?;
        let inner = Arc::clone(&state.inner);
        let join_chat = chat_id.clone();
        // Receiver first so no event between join and pump start is missed.
        let receiver = runtime
            .spawn(async move {
                let tokens = inner.fresh_tokens().await?;
                let receiver = inner.realtime.events();
                if inner.realtime.socket_sid().is_none() {
                    inner.realtime.connect(&tokens).await?;
                }
                inner.realtime.join_chat(&join_chat).await?;
                Ok::<_, OwuiError>(receiver)
            })
            .await
            .map_err(|_| DokkError::Network)??;
        let id = state.next_sub_id.fetch_add(1, Ordering::SeqCst);
        let pump_chat = chat_id.clone();
        let pump = runtime.spawn(async move {
            let mut receiver = receiver;
            loop {
                match receiver.recv().await {
                    Ok(event) => {
                        if event_chat_id(&event) == Some(pump_chat.as_str()) {
                            // Off-lock, off-main: no Rust lock is held here.
                            listener.on_event(map_event(event));
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        listener.on_event(DokkStreamEvent::Resync {
                            chat_id: pump_chat.clone(),
                            message_id: String::new(),
                            last_sequence: None,
                            got_sequence: 0,
                        });
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
        state
            .subscriptions
            .lock()
            .expect("subscription table poisoned")
            .insert(
                id,
                Subscription {
                    chat_id,
                    handle: pump,
                },
            );
        Ok(Arc::new(DokkSubscription { state, id }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::session::fixtures::{tokens, MockRealtime, RecordingStore, SOCKET_SID};
    use crate::ffi::session::SessionState;
    use dokk_owui::MockTransport;
    use serde_json::json;
    use std::sync::Mutex as StdMutex;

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
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            loop {
                if listener.events.lock().unwrap().len() >= count {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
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
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        assert_eq!(*realtime.leaves.lock().unwrap(), vec!["c-1".to_string()]);
        realtime.emit(delta("c-1", 3));
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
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
            dokk_owui::HttpMethod::Post,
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
        // The mock has no real sid; the seam itself is proven by the
        // sid-present completions test in ffi/completions.rs.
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
        // Let the aborted pump reach its pending recv before the next emit.
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        realtime.emit(delta("c-1", 2));
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        assert_eq!(listener.events.lock().unwrap().len(), 1);
    }

    async fn wait_for_generic(events: &StdMutex<Vec<DokkStreamEvent>>, count: usize) {
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            loop {
                if events.lock().unwrap().len() >= count {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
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
        assert!(
            hint.contains("realtime") && hint.contains("Lane 1.1") && hint.contains("Lane 1.4")
        );
    }
}
