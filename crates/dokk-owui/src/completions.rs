//! Chat completions (contract rule 3) and the SSE delta parser.
//!
//! Two request paths exist, matching vendor v0.14.3 exactly:
//!
//! **Existing chat** — `POST /api/chat/completions` MUST include `chat_id`,
//! `id`, `session_id`, and `stream: true`. That exact quad is what makes Open
//! `WebUI` run its own server-side agentic loop (MCP / RAG / open-terminal /
//! subagents) — Dokk never orchestrates tools client-side. The field names
//! `chat_id` and `session_id` are **`snake_case` on the wire**; that is the
//! contract, not an oversight.
//!
//! **New chat** — the vendor-native flow sends `parent_id: null` and OMITS
//! `chat_id` entirely (vendor `main.py:1238`: `is_new_chat = 'parent_id' in
//! form_data and form_data['parent_id'] is None and not form_data.get('chat_id')`).
//! The server assigns a `chat_id` server-side (`main.py:1329-1330`:
//! `metadata['chat_id'] = str(uuid4())`), builds the full DAG history
//! (`main.py:1407-1445`), and persists it. Sending a client-fabricated uuid
//! as `chat_id` against a non-existent chat raises `404 NOT_FOUND`
//! (`main.py:1562-1564`). Use [`CompletionRequest::agentic_new_chat`] for
//! this path; use [`CompletionRequest::agentic`] for existing chats.
//!
//! `session_id` is the **socket.io connection id (`sid`)** of the client's
//! live `/ws/socket.io` connection. Vendor ground truth (v0.14.3):
//! `src/lib/components/chat/Chat.svelte:1817` sets
//! `let sessionId = $socket?.id` and sends it as `session_id` at
//! `Chat.svelte:4344`; the server resolves it with
//! `SESSION_POOL.get(sid)` (`backend/open_webui/socket/main.py:504-508`,
//! called from `backend/open_webui/main.py:1348`), a pool keyed by socket.io
//! connection id. It is **not** the PKCE auth-session row id returned by
//! `/api/v1/auths/sessions/requests` ([`crate::auth::SessionTokens::session_id`])
//! — putting that value here makes the pool lookup miss and interactive /
//! direct-tool event callbacks cannot reach the client.
//!
//! Because a `sid` only exists once the realtime client (Lane 1.1) has
//! connected, `session_id` is an explicit **caller-supplied**
//! [`Option`] on [`CompletionRequest`]. It is never derived from credentials
//! and never fabricated: vendor sends `session_id: undefined` (field omitted)
//! when the socket is not connected, and `main.py:1305` reads it with
//! `form_data.pop('session_id', None)`, so an absent field is vendor-faithful
//! while a placeholder string is not. `stream` is enforced to `true` in
//! serialization even if the struct was constructed with `false`.
//!
//! Rule 2 still gates the call: completions require a PKCE
//! [`AuthSource::Session`]; the credential authorizes the request, it just no
//! longer supplies `session_id`.

pub mod sse_parser;
pub mod stream;
#[cfg(test)]
mod tests_completions;
pub mod types;

pub use sse_parser::{parse_sse_lines, SseParser};
pub use stream::{stream_sse, stream_sse_with};
pub use types::{
    ChatChunk, ChatMessage, ChunkChoice, ChunkDelta, CompletionRequest, Role, SseItem,
    COMPLETIONS_PATH,
};
