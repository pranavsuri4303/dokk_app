//! Envelope decoding: `events` envelopes → [`RealtimeEvent`]s with sequence tracking.

use serde_json::Value;

use super::sequence::{SequenceObservation, SequenceTracker};
use crate::realtime::{
    EventEnvelope, RealtimeEvent, DELTA_FUNCTION_CALL_ARGUMENTS, DELTA_OUTPUT_TEXT,
    DELTA_REASONING_TEXT, ITEM_ADDED, ITEM_DONE, KIND_CHAT_COMPLETION, KIND_CHAT_MESSAGE_ERROR,
    KIND_CHAT_TITLE, KIND_RESPONSE_COMPLETION, KIND_SOURCE, KIND_STATUS,
};

/// Decode one `events` envelope into [`RealtimeEvent`]s with sequence tracking.
///
/// - `internal:true` → suppressed (rule 5). Unknown kinds → verbatim (rule 4).
/// - `response:completion` deltas → `Delta`/`ReasoningDelta`/`ToolArgsDelta`;
///   `output_item.added/done` → `ToolItem`.
/// - `chat:completion` → `Snapshot` or `Done`; error payload alongside `done`
///   also yields `Error`.
/// - Duplicates dropped; gaps emit [`RealtimeEvent::Resync`] before the newer
///   event.
#[must_use]
pub fn decode_envelope(
    envelope: &EventEnvelope,
    tracker: &mut SequenceTracker,
) -> Vec<RealtimeEvent> {
    if envelope.internal {
        return Vec::new();
    }
    let kind = envelope.data.kind.as_str();
    if !matches!(
        kind,
        KIND_RESPONSE_COMPLETION
            | KIND_CHAT_COMPLETION
            | KIND_SOURCE
            | KIND_STATUS
            | KIND_CHAT_MESSAGE_ERROR
            | KIND_CHAT_TITLE
    ) {
        return vec![unrecognized(envelope)];
    }
    let (Some(chat_id), Some(message_id)) =
        (envelope.chat_id.as_deref(), envelope.message_id.as_deref())
    else {
        return vec![unrecognized(envelope)];
    };
    match kind {
        KIND_RESPONSE_COMPLETION => {
            decode_response_completion(envelope, chat_id, message_id, tracker)
        }
        KIND_CHAT_COMPLETION => decode_chat_completion(envelope, chat_id, message_id, tracker),
        KIND_SOURCE => vec![RealtimeEvent::Source {
            chat_id: chat_id.to_string(),
            message_id: message_id.to_string(),
            source: envelope.data.data.clone(),
        }],
        KIND_STATUS => vec![RealtimeEvent::Status {
            chat_id: chat_id.to_string(),
            message_id: message_id.to_string(),
            status: envelope.data.data.clone(),
        }],
        KIND_CHAT_MESSAGE_ERROR => vec![RealtimeEvent::Error {
            chat_id: chat_id.to_string(),
            message_id: message_id.to_string(),
            message: error_message(
                envelope
                    .data
                    .data
                    .get("error")
                    .unwrap_or(&envelope.data.data),
            ),
        }],
        // chat:title data is a plain JSON string (middleware.py:4232).
        KIND_CHAT_TITLE => match envelope.data.data.as_str() {
            Some(title) => vec![RealtimeEvent::Title {
                chat_id: chat_id.to_string(),
                title: title.to_string(),
            }],
            None => vec![unrecognized(envelope)],
        },
        _ => vec![unrecognized(envelope)],
    }
}

fn unrecognized(envelope: &EventEnvelope) -> RealtimeEvent {
    RealtimeEvent::Unrecognized {
        envelope: envelope.clone(),
    }
}

/// Stringify an error payload: `{content: ...}` wrappers are unwrapped;
/// non-string content (objects) becomes JSON text. Never invents fields.
fn error_message(error: &Value) -> String {
    let content = error.get("content").unwrap_or(error);
    match content {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn decode_response_completion(
    envelope: &EventEnvelope,
    chat_id: &str,
    message_id: &str,
    tracker: &mut SequenceTracker,
) -> Vec<RealtimeEvent> {
    let data = &envelope.data.data;
    let sequence = data.get("sequence").and_then(Value::as_i64);
    let mut out = Vec::new();
    match tracker.observe(chat_id, message_id, sequence) {
        SequenceObservation::Duplicate => return out,
        SequenceObservation::Gap { last, got } => out.push(RealtimeEvent::Resync {
            chat_id: chat_id.to_string(),
            message_id: message_id.to_string(),
            last_sequence: last,
            got_sequence: got,
        }),
        SequenceObservation::Apply | SequenceObservation::Unsequenced => {}
    }
    match data.get("type").and_then(Value::as_str).unwrap_or("") {
        DELTA_OUTPUT_TEXT => match data.get("delta").and_then(Value::as_str) {
            Some(delta) => out.push(RealtimeEvent::Delta {
                chat_id: chat_id.to_string(),
                message_id: message_id.to_string(),
                delta: delta.to_string(),
                sequence,
            }),
            None => out.push(unrecognized(envelope)),
        },
        DELTA_REASONING_TEXT => match data.get("delta").and_then(Value::as_str) {
            Some(delta) => out.push(RealtimeEvent::ReasoningDelta {
                chat_id: chat_id.to_string(),
                message_id: message_id.to_string(),
                delta: delta.to_string(),
                sequence,
            }),
            None => out.push(unrecognized(envelope)),
        },
        DELTA_FUNCTION_CALL_ARGUMENTS => match data.get("delta").and_then(Value::as_str) {
            Some(delta) => out.push(RealtimeEvent::ToolArgsDelta {
                chat_id: chat_id.to_string(),
                message_id: message_id.to_string(),
                item_id: data
                    .get("item_id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                delta: delta.to_string(),
                sequence,
            }),
            None => out.push(unrecognized(envelope)),
        },
        ITEM_ADDED | ITEM_DONE => match data.get("item") {
            Some(item) => out.push(RealtimeEvent::ToolItem {
                chat_id: chat_id.to_string(),
                message_id: message_id.to_string(),
                item: item.clone(),
                completed: data.get("type").and_then(Value::as_str) == Some(ITEM_DONE),
            }),
            None => out.push(unrecognized(envelope)),
        },
        _ => out.push(unrecognized(envelope)),
    }
    out
}

fn decode_chat_completion(
    envelope: &EventEnvelope,
    chat_id: &str,
    message_id: &str,
    tracker: &mut SequenceTracker,
) -> Vec<RealtimeEvent> {
    let data = &envelope.data.data;
    let mut out = Vec::new();
    if data.get("done").and_then(Value::as_bool) == Some(true) {
        tracker.finish(chat_id, message_id);
        if let Some(error) = data.get("error").filter(|value| !value.is_null()) {
            out.push(RealtimeEvent::Error {
                chat_id: chat_id.to_string(),
                message_id: message_id.to_string(),
                message: error_message(error),
            });
        }
        out.push(RealtimeEvent::Done {
            chat_id: chat_id.to_string(),
            message_id: message_id.to_string(),
            // Vendor sends '' for unpersisted chats (middleware.py:7074);
            // normalize empty to None (P6).
            title: data
                .get("title")
                .and_then(Value::as_str)
                .filter(|title| !title.is_empty())
                .map(str::to_string),
            output: data
                .get("output")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            usage: data.get("usage").filter(|value| !value.is_null()).cloned(),
        });
        return out;
    }
    if let Some(output) = data.get("output").and_then(Value::as_array) {
        let sequence = data.get("sequence").and_then(Value::as_i64);
        match tracker.observe(chat_id, message_id, sequence) {
            SequenceObservation::Duplicate => return out,
            SequenceObservation::Gap { last, got } => out.push(RealtimeEvent::Resync {
                chat_id: chat_id.to_string(),
                message_id: message_id.to_string(),
                last_sequence: last,
                got_sequence: got,
            }),
            SequenceObservation::Unsequenced => {
                // Approval pause: the live stream drops its baseline.
                tracker.reset(chat_id, message_id);
            }
            SequenceObservation::Apply => {}
        }
        out.push(RealtimeEvent::Snapshot {
            chat_id: chat_id.to_string(),
            message_id: message_id.to_string(),
            output: output.clone(),
            sequence,
        });
        return out;
    }
    if let Some(error) = data.get("error").filter(|value| !value.is_null()) {
        out.push(RealtimeEvent::Error {
            chat_id: chat_id.to_string(),
            message_id: message_id.to_string(),
            message: error_message(error),
        });
        return out;
    }
    out.push(unrecognized(envelope));
    out
}
