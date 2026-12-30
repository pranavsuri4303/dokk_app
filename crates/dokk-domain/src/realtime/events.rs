//! Product-facing [`RealtimeEvent`] enum — decoded from envelopes by the socket.io layer.

use serde_json::Value;
use tokio::sync::broadcast;

use super::envelope::EventEnvelope;

/// One decoded server→client realtime event. Variant set per Lane 1.1.
/// `sequence` is the vendor's monotonic counter; gap/dup tracking lives in
/// the socket.io layer (`dokk-client`).
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub enum RealtimeEvent {
    /// `response.output_text.delta` — incremental assistant text.
    Delta {
        chat_id: String,
        message_id: String,
        delta: String,
        sequence: Option<i64>,
    },
    /// `response.reasoning_text.delta` — incremental reasoning text.
    ReasoningDelta {
        chat_id: String,
        message_id: String,
        delta: String,
        sequence: Option<i64>,
    },
    /// `chat:completion` snapshot with OR-style output items.
    Snapshot {
        chat_id: String,
        message_id: String,
        output: Vec<Value>,
        sequence: Option<i64>,
    },
    /// `response.function_call_arguments.delta` — tool-argument JSON fragment.
    ToolArgsDelta {
        chat_id: String,
        message_id: String,
        /// The `function_call` output item this delta belongs to.
        item_id: String,
        delta: String,
        sequence: Option<i64>,
    },
    /// Tool/subagent output item (`response.output_item.added` / `.done`).
    ToolItem {
        chat_id: String,
        message_id: String,
        item: Value,
        /// `true` for `response.output_item.done`, `false` for `.added`.
        completed: bool,
    },
    /// RAG/knowledge citation (`type:"source"`).
    Source {
        chat_id: String,
        message_id: String,
        source: Value,
    },
    /// Server status update (`status`).
    Status {
        chat_id: String,
        message_id: String,
        status: Value,
    },
    /// Streaming finished (`chat:completion` with `done:true`).
    Done {
        chat_id: String,
        message_id: String,
        title: Option<String>,
        output: Vec<Value>,
        usage: Option<Value>,
    },
    /// Server-reported stream error (`chat:message:error`).
    Error {
        chat_id: String,
        message_id: String,
        message: String,
    },
    /// Chat title update (`chat:title`).
    Title { chat_id: String, title: String },
    /// Sequence gap detected — consumer should re-fetch over REST (R8).
    Resync {
        chat_id: String,
        message_id: String,
        /// Last sequence applied before the gap.
        last_sequence: Option<i64>,
        /// The sequence that exposed the gap.
        got_sequence: i64,
    },
    /// An envelope whose kind is not yet decoded — surfaced verbatim (rule 4).
    Unrecognized {
        /// The raw envelope.
        envelope: EventEnvelope,
    },
}

/// Receiver side of a `RealtimeTransport` event channel (seam in `dokk-client`).
pub type RealtimeEventReceiver = broadcast::Receiver<RealtimeEvent>;
