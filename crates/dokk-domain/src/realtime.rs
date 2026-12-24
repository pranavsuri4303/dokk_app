//! Realtime event shapes — wire envelopes and the decoded product-facing enum.

pub mod envelope;
pub mod events;

pub use envelope::{
    EventData, EventEnvelope, DELTA_FUNCTION_CALL_ARGUMENTS, DELTA_OUTPUT_TEXT,
    DELTA_REASONING_TEXT, EVENTS_CHAT_EVENT_NAME, EVENTS_EVENT_NAME, ITEM_ADDED, ITEM_DONE,
    KIND_CHAT_COMPLETION, KIND_CHAT_MESSAGE_ERROR, KIND_CHAT_TITLE, KIND_RESPONSE_COMPLETION,
    KIND_SOURCE, KIND_STATUS, REALTIME_CHANNEL_CAPACITY, USER_JOIN_EVENT_NAME,
};
pub use events::{RealtimeEvent, RealtimeEventReceiver};
