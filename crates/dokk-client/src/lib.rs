//! dokk-client — pure-Rust client SDK for the Dokk wire contract (`Open WebUI` `v0.14.3` is the wire-compat floor).
//!
//! Crate-level rules (see docs/agents/_playbook.md):
//! - `#![forbid(unsafe_code)]`
//! - No macOS-only crates: the transport is an async trait so a WASM
//!   implementation can drop in later.
//! - `Open WebUI` chat history is a UUID-keyed DAG (`parentId` / `childrenIds`,
//!   camelCase `history.currentId`). Timestamp units are split and must be
//!   converted explicitly, never guessed by magnitude: message `timestamp` and
//!   the chat-level `updated_at` / `created_at` columns (`ChatDoc`,
//!   `ChatListEntry`; vendor `models/chats.py` uses `int(time.time())`) are
//!   Unix **seconds**; only the nested frontend `chat.timestamp` is Unix
//!   **milliseconds**. Flatten `currentId -> root` here, with unit tests,
//!   before anything crosses `UniFFI`.
//!
//! ## The five contract rules, as encoded in this crate
//!
//! 1. **DAG, not a list** — [`chats`] owns `History`, [`chats::flatten_thread`],
//!    and the exhaustive branch/cycle/orphan tests.
//! 2. **Auth is split** — [`auth`] owns [`AuthSource`]: `sk-...` keys for REST
//!    only; PKCE [`SessionTokens`] for everything realtime. The [`realtime`]
//!    trait accepts `SessionTokens` at the type level.
//! 3. **Server-side agentic loop** — [`completions`] serializes `chat_id`,
//!    `id`, and `stream: true` exactly, plus `session_id` — the socket.io
//!    connection id (`sid`), required whenever a realtime connection exists,
//!    omitted when no socket is connected, never fabricated — and parses
//!    SSE deltas.
//! 4. **The contract file is the truth** — types live in [`resources`] /
//!    [`chats`] with `#[serde(default)]` + "undocumented — do not rely" for
//!    anything beyond the pinned fields.
//! 5. **Subagents are Workspace Models** — no client-side loop exists here;
//!    tool/citation events are modeled in [`realtime`] and rendered upstream.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod auth;
pub mod chats;
pub mod client;
pub mod completions;
pub mod error;
pub mod mock;
pub mod realtime;
pub mod resources;
pub mod socketio;
pub mod transport;

pub use auth::{AuthSource, SessionTokens};
pub use chats::{flatten_thread, ChatBody, ChatDoc, History, RawMessage};
pub use client::DokkClient;
pub use completions::{ChatChunk, ChatMessage, CompletionRequest, Role};
pub use error::DokkClientError;
pub use mock::MockTransport;
pub use realtime::{EventEnvelope, RealtimeEvent, RealtimeTransport, UnimplementedRealtime};
pub use resources::{
    ChatListEntry, DokkClientAccessGrant, DokkClientModel, DokkClientModelDetail,
    DokkClientModelUser, KnowledgeEntry,
};
pub use socketio::SocketIoRealtime;
pub use transport::{HttpMethod, Transport, TransportRequest, TransportResponse};
