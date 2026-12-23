//! Real-time streaming seam for `/ws/socket.io` — trait + event types only.
//!
//! ## Contract rule 2, encoded in the signature
//!
//! socket.io **rejects `sk-...` API keys**. [`RealtimeTransport::connect`]
//! takes `&SessionTokens` — the native-client PKCE session — so it is
//! *structurally impossible* to point an API key at the socket transport.
//!
//! ## Wire ground truth (audit §1, vendor v0.14.3 @ `dd63cdd5`)
//!
//! - EIO4 / Socket.IO protocol v5, websocket-only, path `/ws/socket.io`.
//! - CONNECT auth dict `{"token": <access JWT>}` (`socket/main.py:742-754`);
//!   in-place rotation via `user-join` `{"auth":{"token":<new>}}` with object
//!   ack `{id,name}` (`socket/main.py:801-805`). `session:refresh` is
//!   browser-cookie-only and must never be used natively.
//! - Chat room join/leave: emit `events:chat`
//!   `{chat_id, data:{type:"join"|"leave"}}` → **boolean ack**
//!   (`socket/main.py:1064-1113`).
//! - All server→client stream events arrive on event name **`events`**, but
//!   the envelope is **not universal**: each emitting handler builds its own
//!   shape and only `data:{type, data?}` is common to all of them
//!   (message events `socket/main.py:1903-1913`; shared chat-room copies
//!   `:1947-1958`; typing `:1085-1096`; data-only notices such as
//!   `access:updated` `:696`). [`EventEnvelope`] models the union with every
//!   key except `data` optional; see the contract slice
//!   `docs/api/domains/realtime.json` (`x-dokk-events.envelope_variants`).
//! - `sequence` is monotonic; gaps/dupes require a client resync
//!   (frontend `Chat.svelte:1828-1876`).
//!
//! ## Scope of this module
//!
//! The seam trait, the envelope wire types, and the product-facing
//! [`RealtimeEvent`] surface. Envelope **decoding**, sequence tracking /
//! gap→resync, reconnect, and token rotation plumbing live in
//! [`crate::socketio`] (Lane 1.1, behind `socketio-next =0.2.1` adopted by
//! `docs/spikes/socketio-client.md`; native-only under the `realtime`
//! Cargo feature, R7 — WASM keeps the stub).

pub mod envelope;
pub mod events;
mod rt_trait;
#[cfg(test)]
mod tests_realtime;

pub use envelope::{
    EventData, EventEnvelope, DELTA_FUNCTION_CALL_ARGUMENTS, DELTA_OUTPUT_TEXT,
    DELTA_REASONING_TEXT, EVENTS_CHAT_EVENT_NAME, EVENTS_EVENT_NAME, ITEM_ADDED, ITEM_DONE,
    KIND_CHAT_COMPLETION, KIND_CHAT_MESSAGE_ERROR, KIND_CHAT_TITLE, KIND_RESPONSE_COMPLETION,
    KIND_SOURCE, KIND_STATUS, REALTIME_CHANNEL_CAPACITY, USER_JOIN_EVENT_NAME,
};
pub use events::{RealtimeEvent, RealtimeEventReceiver};
pub use rt_trait::{RealtimeTransport, UnimplementedRealtime, REALTIME_NOT_IMPLEMENTED_HINT};
