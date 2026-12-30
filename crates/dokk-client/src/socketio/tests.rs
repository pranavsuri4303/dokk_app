//! Unit tests for the `socketio` module.
//!
//! Shared helpers and module root. Topic tests live in `tests/<topic>.rs`.

use serde_json::{json, Value};

use super::*;
use crate::auth::SessionTokens;
use crate::error::DokkClientError;
use crate::realtime::{
    EventData, EventEnvelope, RealtimeEvent, RealtimeTransport, DELTA_FUNCTION_CALL_ARGUMENTS,
    DELTA_OUTPUT_TEXT, DELTA_REASONING_TEXT, ITEM_ADDED, ITEM_DONE, KIND_CHAT_COMPLETION,
    KIND_CHAT_MESSAGE_ERROR, KIND_CHAT_TITLE, KIND_RESPONSE_COMPLETION, KIND_SOURCE, KIND_STATUS,
};

/// Shared test helper: build a minimal event envelope with both ids.
fn envelope(kind: &str, data: Value) -> EventEnvelope {
    EventEnvelope {
        chat_id: Some("chat-1".into()),
        message_id: Some("msg-1".into()),
        internal: false,
        user_id: None,
        user: None,
        shared: None,
        data: EventData {
            kind: kind.into(),
            data,
        },
    }
}

/// Shared test helper: a response:completion delta carrying `sequence`.
fn delta(kind: &str, sequence: i64) -> EventEnvelope {
    envelope(
        KIND_RESPONSE_COMPLETION,
        json!({
            "type": kind,
            "item_id": "item-1",
            "output_index": 0,
            "content_index": 0,
            "delta": "He",
            "sequence": sequence,
        }),
    )
}

/// Shared test helper: synthetic session tokens (synthetic token only).
fn session(token: &str) -> SessionTokens {
    SessionTokens {
        session_id: "sess-1".into(),
        access_token: token.into(),
        refresh_token: None,
        expires_at_unix_ms: i64::MAX,
        refresh_expires_at_unix_ms: i64::MAX,
    }
}

// Topic modules — keep each ≤500 lines (R1 file-length gate).
mod client;
mod decode;
mod payloads;
mod sequence;
mod token_store;
