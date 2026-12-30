use dokk_client::realtime::RealtimeEvent;

use super::events::DokkStreamEvent;

fn json_text(value: &serde_json::Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// Flat mapping; wire envelopes stay in `dokk-client` (P2).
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
pub(crate) fn event_chat_id(event: &RealtimeEvent) -> Option<&str> {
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
