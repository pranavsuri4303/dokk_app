#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum DokkStreamEvent {
    Delta {
        chat_id: String,
        message_id: String,
        delta: String,
        sequence: Option<i64>,
    },
    ReasoningDelta {
        chat_id: String,
        message_id: String,
        delta: String,
        sequence: Option<i64>,
    },
    Snapshot {
        chat_id: String,
        message_id: String,
        output_json: String,
        sequence: Option<i64>,
    },
    ToolArgsDelta {
        chat_id: String,
        message_id: String,
        item_id: String,
        delta: String,
        sequence: Option<i64>,
    },
    ToolItem {
        chat_id: String,
        message_id: String,
        item_json: String,
        completed: bool,
    },
    Source {
        chat_id: String,
        message_id: String,
        source_json: String,
    },
    Status {
        chat_id: String,
        message_id: String,
        status_json: String,
    },
    Done {
        chat_id: String,
        message_id: String,
        title: Option<String>,
        output_json: String,
        usage_json: Option<String>,
    },
    Error {
        chat_id: String,
        message_id: String,
        message: String,
    },
    Title {
        chat_id: String,
        title: String,
    },
    Resync {
        chat_id: String,
        message_id: String,
        last_sequence: Option<i64>,
        got_sequence: i64,
    },
    Unrecognized {
        envelope_json: String,
    },
}

/// Sync event sink, Swift-implemented, never invoked under a Rust lock.
#[uniffi::export(with_foreign)]
pub trait DokkEventListener: Send + Sync {
    fn on_event(&self, event: DokkStreamEvent);
}
