//! Product-facing [`RealtimeEvent`] enum — the typed surface decoded from
//! [`super::envelope::EventEnvelope`] by the socket.io layer (Lane 1.1).

use serde_json::Value;
use tokio::sync::broadcast;

use super::envelope::EventEnvelope;

/// One decoded server → client realtime event (product-facing surface).
///
/// Variant set per plan Lane 1.1: deltas, snapshots, tool output items,
/// citations, status, done, error, title, plus the [`Self::Resync`] marker.
/// `sequence` is the vendor's monotonic counter where the audited shapes
/// carry it; decoding and gap/dup → resync tracking live in
/// [`crate::socketio`] (`decode_envelope`, `SequenceTracker`).
#[derive(Debug, Clone, PartialEq)]
pub enum RealtimeEvent {
    /// Incremental assistant text (`response.output_text.delta`).
    Delta {
        /// Chat the delta belongs to.
        chat_id: String,
        /// Assistant message being streamed.
        message_id: String,
        /// Text delta (may be empty).
        delta: String,
        /// Vendor monotonic sequence, when present.
        sequence: Option<i64>,
    },
    /// Incremental reasoning text (`response.reasoning_text.delta`).
    ReasoningDelta {
        /// Chat the delta belongs to.
        chat_id: String,
        /// Assistant message being streamed.
        message_id: String,
        /// Reasoning text delta.
        delta: String,
        /// Vendor monotonic sequence, when present.
        sequence: Option<i64>,
    },
    /// Output snapshot (`chat:completion` `{output, sequence}`).
    Snapshot {
        /// Chat the snapshot belongs to.
        chat_id: String,
        /// Assistant message being streamed.
        message_id: String,
        /// OR-style output items (opaque until Lane 1.1 decodes them).
        output: Vec<Value>,
        /// Vendor monotonic sequence, when present.
        sequence: Option<i64>,
    },
    /// Incremental tool-call arguments
    /// (`response.function_call_arguments.delta`,
    /// `middleware.py:5871-5878`). `item_id` is the `function_call` item id.
    ToolArgsDelta {
        /// Chat the delta belongs to.
        chat_id: String,
        /// Assistant message being streamed.
        message_id: String,
        /// The `function_call` output item the arguments belong to.
        item_id: String,
        /// Argument-text delta (JSON fragment).
        delta: String,
        /// Vendor monotonic sequence, when present.
        sequence: Option<i64>,
    },
    /// A tool/subagent output item (`function_call`, `function_call_output`
    /// inside `response.output_item.added/done` — NOT a separate `tool`
    /// event; `middleware.py:5844-5850,6036-6042,6420-6428`).
    ToolItem {
        /// Chat the item belongs to.
        chat_id: String,
        /// Assistant message the item belongs to.
        message_id: String,
        /// The output item payload (opaque until Lane 1.1 decodes it).
        item: Value,
        /// `true` for `response.output_item.done`, `false` for `.added`.
        completed: bool,
    },
    /// A RAG/knowledge citation (`type:"source"`
    /// `{source:{name,url}, document[], metadata[]}`).
    Source {
        /// Chat the citation belongs to.
        chat_id: String,
        /// Message the citation belongs to.
        message_id: String,
        /// Citation payload (opaque until Lane 1.1 decodes it).
        source: Value,
    },
    /// Server status update (`status`).
    Status {
        /// Chat the status belongs to.
        chat_id: String,
        /// Message the status belongs to.
        message_id: String,
        /// Status payload (opaque until Lane 1.1 decodes it).
        status: Value,
    },
    /// Streaming finished (`chat:completion` `{done:true, output, title,
    /// usage?}`).
    Done {
        /// Chat that finished.
        chat_id: String,
        /// Completed assistant message.
        message_id: String,
        /// Server-generated title, when present.
        title: Option<String>,
        /// Final OR-style output items.
        output: Vec<Value>,
        /// Usage payload, when present.
        usage: Option<Value>,
    },
    /// Server-reported stream error (`chat:message:error`).
    Error {
        /// Chat the error belongs to.
        chat_id: String,
        /// Message the error belongs to.
        message_id: String,
        /// Error description.
        message: String,
    },
    /// Chat title update (`chat:title`).
    Title {
        /// Chat whose title changed.
        chat_id: String,
        /// New title.
        title: String,
    },
    /// A per-message sequence gap was detected (`sequence > last + 1`;
    /// frontend ground truth `Chat.svelte:1828-1876` calls `refreshChat()`).
    /// The consumer should re-fetch the chat over REST — the server stays
    /// the source of truth (R8); Dokk never reconstructs missed deltas
    /// client-side. The gap-exposing event is still delivered after this
    /// marker (it is the newest state), mirroring the frontend's
    /// post-refresh queue drain.
    Resync {
        /// Chat whose stream needs a REST re-fetch.
        chat_id: String,
        /// Assistant message whose stream gapped.
        message_id: String,
        /// Last sequence applied before the gap (`None` when the first
        /// observed event already jumped ahead of 1).
        last_sequence: Option<i64>,
        /// The sequence that exposed the gap.
        got_sequence: i64,
    },
    /// An envelope whose kind this client does not decode yet. Surfaced
    /// verbatim instead of being dropped or guessed (rule 4).
    Unrecognized {
        /// The raw envelope.
        envelope: EventEnvelope,
    },
}

/// Receiver side of a [`super::rt_trait::RealtimeTransport`] event channel.
pub type RealtimeEventReceiver = broadcast::Receiver<RealtimeEvent>;
