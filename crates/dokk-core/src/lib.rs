//! dokk-core — the `UniFFI` boundary between the Rust core and native `SwiftUI`.
//!
//! Exposes only flat, Swift-friendly records (`DokkChat`, `DokkMessage`,
//! `DokkModel`, `DokkController`). All wire DAG flattening happens in
//! `dokk-client` before types cross this boundary — a HashMap-keyed DAG, an
//! async generic, or an `DokkClientError` never appears on the `UniFFI` surface
//! (SPEC.md bans "async or generic types crossing the FFI": flat data only).
//!
//! The surface lives in the `ffi` module tree, one file per domain
//! (invariant R1). The documented pattern every domain lane copies — one
//! exported `impl DokkController` block per file, all async work routed
//! through the `dispatch` seam — is at the top of `ffi/mod.rs`.
//!
//! Design decisions encoded here:
//! - Timestamps keep their wire units behind unit-explicit field names:
//!   `DokkMessage.timestamp_unix_s` (message-level, seconds) and
//!   `DokkChat.updated_at_unix_ms` (chat-level, milliseconds) — rule 1.
//! - `DokkController::send_message` runs the rule-3 completion (mandatory
//!   `chat_id` / `id` / `stream: true`, plus `session_id`) over the buffered
//!   HTTP transport and returns the final assembled text; incremental
//!   streaming-over-FFI is Milestone 2 and will ride `dokk-client::realtime`.
//!   The wire `session_id` is the caller's socket.io connection id (`sid`,
//!   vendor `Chat.svelte:1817`), *not* the PKCE auth-session id. Until the
//!   Lane 1.1 realtime client can supply a real `sid`, it is `None` and the
//!   field is omitted on the wire (vendor-faithful) — never fabricated.
//!   Placeholder not-implemented errors map to a dedicated
//!   `DokkError::Unimplemented` variant so Swift can distinguish "not wired
//!   yet" from a genuine network failure.

// `UniFFI` 0.33 proc-macro scaffolding generates safe Rust (`#[unsafe(no_mangle)]`
// attributes are 2024-edition syntax, not unsafe blocks). Verified:
// `cargo check -p dokk-core` compiles with the workspace `unsafe_code = "deny"`
// in force; no allow-annotation is needed at the include site.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

uniffi::setup_scaffolding!();

mod ffi;

pub use ffi::{
    classify_auth_detail, AuthReaction, DokkChat, DokkController, DokkError, DokkFolder,
    DokkKnowledge, DokkMessage, DokkModel, DokkPin, DokkSessionEvent, DokkSessionEventsPage,
    DokkWorkspaceFileBytes, DokkWorkspaceFileEntry, DokkWorkspaceFileListing,
    DokkWorkspaceFileSearchMatch, DokkWorkspaceFileSearchResult, DokkWorkspaceFileStat,
    DokkWorkspaceFileText, DETAIL_ACCESS_PROHIBITED, DETAIL_DEFAULT, DETAIL_INVALID_TOKEN,
    DETAIL_INVALID_TOKEN_SESSION, DETAIL_NOT_AUTHENTICATED, DETAIL_NOT_FOUND, DETAIL_UNAUTHORIZED,
};
