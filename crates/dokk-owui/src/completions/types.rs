//! Completion request/response types (contract rule 3).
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

use serde::ser::SerializeStruct as _;
use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::error::OwuiError;
use crate::transport::TransportRequest;

/// Wire path for completions.
pub const COMPLETIONS_PATH: &str = "/api/chat/completions";

/// Message role on the completion wire (rule 3 values).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// End-user text.
    User,
    /// Model output.
    Assistant,
    /// System/developer instruction.
    System,
}

/// One message in a completion request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    /// Authoring role.
    pub role: Role,
    /// Full message text.
    pub content: String,
}

impl ChatMessage {
    /// Convenience constructor.
    #[must_use]
    pub fn new(role: Role, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
        }
    }
}

/// Body of `POST /api/chat/completions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionRequest {
    /// Model id selected from `GET /api/v1/models`.
    pub model: String,
    /// Conversation context for the request (flattened DAG + new prompt).
    pub messages: Vec<ChatMessage>,
    /// Persisted chat uuid. `Some` for existing chats (rule 3); `None` for
    /// the vendor-native new-chat path ([`CompletionRequest::agentic_new_chat`]),
    /// which sends `parent_id: null` instead and lets the server assign one
    /// (`main.py:1238`, `:1329-1330`).
    pub chat_id: Option<String>,
    /// Fresh uuid per request.
    pub id: String,
    /// Socket.io connection id (`sid`) of the caller's live `/ws/socket.io`
    /// connection (vendor `Chat.svelte:1817`, `$socket?.id`). Caller-supplied
    /// and wired by the Lane 1.1 realtime client; `None` omits the field on
    /// the wire exactly as vendor does while the socket is disconnected
    /// (`main.py:1305`: `form_data.pop('session_id', None)`). This is never
    /// the PKCE auth-session id and never a fabricated value (rule 3/4).
    pub session_id: Option<String>,
    /// DAG-branch intent. `None` (default) → existing-chat path (serialize
    /// `chat_id`, omit `parent_id`). `Some(None)` → new-chat path (serialize
    /// `parent_id: null`, omit `chat_id` — vendor `main.py:1238`, `:1329-1330`).
    /// `Some(Some(uuid))` → explicit parentId for a follow-up (not yet in use).
    /// Set automatically by [`CompletionRequest::agentic`] and
    /// [`CompletionRequest::agentic_new_chat`].
    pub parent_id: Option<Option<String>>,
    /// Must be `true` for the agentic loop; serialization always emits `true`
    /// regardless of this field's value.
    pub stream: bool,
}

impl Serialize for CompletionRequest {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        // New-chat path: parent_id is Some(None) → serialize parent_id: null,
        // omit chat_id. Existing-chat path: parent_id is None → serialize
        // chat_id (if Some), omit parent_id.
        let is_new_chat = matches!(&self.parent_id, Some(None));
        let has_chat_id = !is_new_chat && self.chat_id.is_some();
        let field_count = 4 // model, messages, id, stream
            + usize::from(has_chat_id)
            + usize::from(self.session_id.is_some())
            + usize::from(self.parent_id.is_some());
        let mut state = serializer.serialize_struct("CompletionRequest", field_count)?;
        state.serialize_field("model", &self.model)?;
        state.serialize_field("messages", &self.messages)?;
        state.serialize_field("id", &self.id)?;
        if has_chat_id {
            // &Option<String> serializes as the inner string (since it's Some).
            state.serialize_field("chat_id", &self.chat_id)?;
        }
        // Vendor omits `session_id` when `$socket?.id` is undefined
        // (Chat.svelte:4344 → JSON.stringify drops the key). Omit — never
        // `null`, `""`, or a placeholder.
        if let Some(sid) = &self.session_id {
            state.serialize_field("session_id", sid)?;
        }
        // parent_id serializes as: None (field omitted), Some(None) → null,
        // Some(Some(id)) → "<uuid>"
        if let Some(parent) = &self.parent_id {
            state.serialize_field("parent_id", parent)?;
        }
        // A25: `stream: false` is not representable on the wire.
        state.serialize_field("stream", &true)?;
        state.end()
    }
}

impl CompletionRequest {
    /// Construct the mandatory agentic-loop request for an **existing chat**
    /// with `stream: true`.
    ///
    /// `chat_id` must reference a persisted chat on the server — sending a
    /// client-fabricated uuid that does not exist raises `404 NOT_FOUND`
    /// (`main.py:1562-1564`). For a fresh conversation, use
    /// [`CompletionRequest::agentic_new_chat`] instead.
    ///
    /// `session_id` is the caller's socket.io `sid` ([`CompletionRequest::session_id`]).
    /// Pass `None` until the Lane 1.1 realtime client can supply a real one;
    /// the field is then omitted on the wire rather than fabricated.
    #[must_use]
    pub fn agentic(
        model: impl Into<String>,
        messages: Vec<ChatMessage>,
        chat_id: impl Into<String>,
        id: impl Into<String>,
        session_id: Option<String>,
    ) -> Self {
        Self {
            model: model.into(),
            messages,
            chat_id: Some(chat_id.into()),
            id: id.into(),
            session_id,
            stream: true,
            parent_id: None,
        }
    }

    /// Construct a **new-chat** request using the vendor-native flow.
    ///
    /// Sends `parent_id: null` and omits `chat_id` entirely. The server
    /// detects this (`main.py:1238`), assigns a fresh `chat_id`
    /// (`main.py:1329-1330`), builds the full DAG history (`main.py:1407-1445`),
    /// and persists the chat server-side. The response chunks do not expose
    /// the server-assigned `chat_id`; callers receive the stream but must
    /// treat the conversation as "created server-side" until the chats domain
    /// (GET /api/v1/chats/) provides it.
    ///
    /// `id` is a client-generated uuid for the new assistant message node
    /// (the vendor frontend's `responseMessageId`); it is always sent.
    ///
    /// `session_id` follows the same rule as [`CompletionRequest::agentic`].
    #[must_use]
    pub fn agentic_new_chat(
        model: impl Into<String>,
        messages: Vec<ChatMessage>,
        id: impl Into<String>,
        session_id: Option<String>,
    ) -> Self {
        Self {
            model: model.into(),
            messages,
            chat_id: None,
            id: id.into(),
            session_id,
            stream: true,
            parent_id: Some(None),
        }
    }

    /// The wire JSON, used by transports and tests alike.
    ///
    /// # Errors
    ///
    /// Only if serde itself fails (unreachable for these types).
    pub fn to_value(&self) -> Result<serde_json::Value, OwuiError> {
        serde_json::to_value(self).map_err(OwuiError::from)
    }

    /// Build the transport request for this completion.
    ///
    /// # Errors
    ///
    /// See [`CompletionRequest::to_value`].
    pub fn transport_request(&self, auth: AuthSource) -> Result<TransportRequest, OwuiError> {
        Ok(TransportRequest::post(
            COMPLETIONS_PATH,
            auth,
            self.to_value()?,
        ))
    }
}

/// OpenAI-style delta inside a streamed chunk.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
pub struct ChunkDelta {
    /// Role, present only on the first chunk typically.
    #[serde(default)]
    pub role: Option<String>,
    /// Incremental text; `null` on tool-only chunks.
    #[serde(default)]
    pub content: Option<String>,
}

/// One choice within a streamed chunk.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
pub struct ChunkChoice {
    /// Incremental fields.
    #[serde(default)]
    pub delta: ChunkDelta,
    /// `"stop"` / `"length"` / … on the final chunk (absent earlier).
    #[serde(default)]
    pub finish_reason: Option<String>,
}

/// One SSE `data:` payload from the completion stream.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ChatChunk {
    /// Chunk id (undocumented stability — do not rely).
    #[serde(default)]
    pub id: String,
    /// Choices carried by this chunk.
    #[serde(default)]
    pub choices: Vec<ChunkChoice>,
}

impl ChatChunk {
    /// Concatenated text content of every delta in this chunk.
    #[must_use]
    pub fn delta_text(&self) -> String {
        self.choices
            .iter()
            .filter_map(|c| c.delta.content.as_deref())
            .collect::<String>()
    }

    /// Whether any choice reports a finish reason.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.choices.iter().any(|c| c.finish_reason.is_some())
    }
}

/// A decoded item from the SSE byte stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SseItem {
    /// A parsed [`ChatChunk`].
    Chunk(ChatChunk),
    /// The `data: [DONE]` terminator.
    Done,
    /// A `data:` line that is neither valid JSON nor `[DONE]` — surfaced so
    /// callers can log or ignore without killing the stream.
    Malformed(String),
}
