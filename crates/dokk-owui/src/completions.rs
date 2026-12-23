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

use serde::ser::SerializeStruct as _;
use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::error::OwuiError;
use crate::transport::{Transport, TransportRequest};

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

/// Incremental SSE line parser.
///
/// Feed raw text as it arrives; only lines terminated by `\n` are processed,
/// so a chunk that splits mid-JSON line is held until the next push.
#[derive(Debug, Default)]
pub struct SseParser {
    pending: String,
}

impl SseParser {
    /// New empty parser.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Append text and return all items completed by this append.
    pub fn push(&mut self, text: &str) -> Vec<SseItem> {
        let mut items = Vec::new();
        for ch in text.chars() {
            if ch == '\n' {
                let line = std::mem::take(&mut self.pending);
                if let Some(item) = SseParser::handle_line(&line) {
                    items.push(item);
                }
            } else {
                self.pending.push(ch);
            }
        }
        items
    }

    /// Flush a trailing unterminated line (stream end without final `\n`).
    pub fn finish(&mut self) -> Vec<SseItem> {
        let line = std::mem::take(&mut self.pending);
        SseParser::handle_line(&line).into_iter().collect()
    }

    fn handle_line(raw: &str) -> Option<SseItem> {
        let line = raw.trim_end_matches('\r');
        // SSE comments, field lines other than `data:`, and blank separator
        // lines carry no chunk payload.
        let rest = line.strip_prefix("data:")?;
        let payload = rest.strip_prefix(' ').unwrap_or(rest).trim();
        if payload == "[DONE]" {
            return Some(SseItem::Done);
        }
        if payload.is_empty() {
            return None;
        }
        match serde_json::from_str::<ChatChunk>(payload) {
            Ok(chunk) => Some(SseItem::Chunk(chunk)),
            Err(_) => Some(SseItem::Malformed(payload.to_string())),
        }
    }
}

/// Parse a complete SSE buffer in one shot.
///
/// A trailing line without a final `\n` is treated as complete here (this is
/// the whole-buffer convenience API; use [`SseParser`] for incremental input).
#[must_use]
pub fn parse_sse_lines(buf: &str) -> Vec<SseItem> {
    let mut parser = SseParser::new();
    let mut items = parser.push(buf);
    items.extend(parser.finish());
    items
}

/// Stream parsed [`ChatChunk`]s for a completion request.
///
/// Rule 3: existing-chat requests carry `chat_id`, `id`, `stream: true`;
/// new-chat requests (`agentic_new_chat`) carry `parent_id: null` and omit
/// `chat_id`. Both add `session_id` when the caller has a socket.io `sid`,
/// and require a PKCE [`AuthSource::Session`]. Non-session credentials yield a single
/// [`OwuiError::NotConfigured`] error item without touching the transport.
/// Use [`stream_sse_with`] when you need to observe malformed lines; this
/// variant drops them.
///
/// The stream terminates on `data: [DONE]` (no further transport polling) or
/// when the transport closes.
pub fn stream_sse(
    transport: std::sync::Arc<dyn Transport>,
    auth: AuthSource,
    req: CompletionRequest,
) -> futures::stream::BoxStream<'static, Result<ChatChunk, OwuiError>> {
    use futures::StreamExt as _;

    stream_sse_with(transport, auth, req)
        .filter_map(|item| async {
            match item {
                Ok(SseItem::Chunk(c)) => Some(Ok(c)),
                Ok(SseItem::Done | SseItem::Malformed(_)) => None,
                Err(e) => Some(Err(e)),
            }
        })
        .boxed()
}

struct StreamState {
    transport: std::sync::Arc<dyn Transport>,
    auth: Option<AuthSource>,
    req: Option<CompletionRequest>,
    bytes: Option<crate::transport::ByteStream>,
    queued: std::collections::VecDeque<SseItem>,
    undecoded: Vec<u8>,
    parser: SseParser,
    finished: bool,
}

/// Like [`stream_sse`] but yields every parsed [`SseItem`] plus transport errors.
///
/// Bytes are decoded incrementally: a chunk boundary may split an SSE line or
/// even a multibyte UTF-8 character, and neither corrupts the output.
/// `data: [DONE]` terminates the stream immediately: nothing after it is
/// yielded and the transport stream is not polled again.
pub fn stream_sse_with(
    transport: std::sync::Arc<dyn Transport>,
    auth: AuthSource,
    req: CompletionRequest,
) -> futures::stream::BoxStream<'static, Result<SseItem, OwuiError>> {
    use futures::stream::unfold;
    use futures::StreamExt as _;

    unfold(
        StreamState {
            transport,
            auth: Some(auth),
            req: Some(req),
            bytes: None,
            queued: std::collections::VecDeque::new(),
            undecoded: Vec::new(),
            parser: SseParser::new(),
            finished: false,
        },
        move |mut s| async move {
            use futures::StreamExt as _;
            loop {
                if let Some(item) = s.queued.pop_front() {
                    return Some((Ok(item), s));
                }
                if s.finished {
                    return None;
                }
                // Phase 1: validate credential + connect (once).
                if s.bytes.is_none() && s.req.is_some() {
                    let req = s.req.take().unwrap_or_else(|| unreachable!("checked"));
                    let auth = s.auth.take().unwrap_or(AuthSource::Anonymous);
                    // Rule 2 gate: completions require a PKCE session
                    // credential. The credential only *authorizes* the request;
                    // the wire `session_id` is the caller-supplied socket.io
                    // `sid` already on `req` and is never derived from here
                    // (the PKCE auth-session id is a different value — see the
                    // module docs).
                    match &auth {
                        AuthSource::Session(tokens) if !tokens.session_id.is_empty() => {}
                        _ => {
                            s.finished = true;
                            return Some((
                                Err(OwuiError::NotConfigured(
                                    "PKCE session required — run dokk login".into(),
                                )),
                                s,
                            ));
                        }
                    }
                    let next = match req.transport_request(auth) {
                        Err(e) => Err(e),
                        Ok(treq) => s.transport.stream(treq).await,
                    };
                    match next {
                        Ok(stream) => s.bytes = Some(stream),
                        Err(e) => {
                            s.finished = true;
                            return Some((Err(e), s));
                        }
                    }
                }
                // Phase 2: pull bytes.
                let Some(bytes) = s.bytes.as_mut() else {
                    // connect errored earlier; surface nothing further
                    return None;
                };
                match bytes.next().await {
                    Some(Ok(chunk)) => {
                        let items = items_from_bytes(&mut s.undecoded, &mut s.parser, &chunk);
                        let mut stop = false;
                        for item in items {
                            let is_done = matches!(item, SseItem::Done);
                            s.queued.push_back(item);
                            if is_done {
                                stop = true;
                                break;
                            }
                        }
                        if stop {
                            // [DONE] terminates: drop the transport stream so it
                            // is never polled again; discard any trailing text.
                            s.finished = true;
                            s.bytes = None;
                            s.undecoded.clear();
                        }
                    }
                    Some(Err(e)) => {
                        s.finished = true;
                        return Some((Err(e), s));
                    }
                    None => {
                        // Transport closed: flush any unterminated final line.
                        let items = s.parser.finish();
                        let mut stop = false;
                        for item in items {
                            let is_done = matches!(item, SseItem::Done);
                            s.queued.push_back(item);
                            if is_done {
                                stop = true;
                                break;
                            }
                        }
                        if stop {
                            s.undecoded.clear();
                        }
                        s.finished = true;
                    }
                }
            }
        },
    )
    .boxed()
}

/// Decode buffered chunk text into SSE items, holding back an incomplete
/// UTF-8 tail so multibyte characters never straddle chunk boundaries.
fn items_from_bytes(undecoded: &mut Vec<u8>, parser: &mut SseParser, bytes: &[u8]) -> Vec<SseItem> {
    undecoded.extend_from_slice(bytes);
    // `SseParser::push` itself buffers unterminated lines, so the only
    // hazard here is a split multibyte character: consume everything that is
    // valid UTF-8 and leave the remainder for the next chunk.
    let consumed = match std::str::from_utf8(undecoded) {
        Ok(_) => undecoded.len(),
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        Err(e) => e.valid_up_to() + e.error_len().unwrap_or(1),
    };
    if consumed == 0 {
        return Vec::new();
    }
    let head: Vec<u8> = undecoded.drain(..consumed).collect();
    let text = String::from_utf8_lossy(&head);
    parser.push(&text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::SessionTokens;
    use crate::mock::MockTransport;
    use crate::transport::HttpMethod;
    use futures::StreamExt as _;
    use serde_json::json;
    use std::sync::Arc;

    fn session_auth() -> AuthSource {
        AuthSource::Session(SessionTokens {
            session_id: "session-real".into(),
            access_token: "token".into(),
            refresh_token: None,
            expires_at_unix_ms: i64::MAX,
            refresh_expires_at_unix_ms: i64::MAX,
        })
    }

    /// A synthetic socket.io connection id (shaped like an engine.io `sid`,
    /// not a UUID — it is not the PKCE auth-session id).
    const SOCKET_SID: &str = "sid-xK9pQ2mN7vR4tL8w";

    #[test]
    fn completion_request_wire_field_names_are_snake_case() {
        let req = CompletionRequest::agentic(
            "qwen3.8-flash",
            vec![ChatMessage::new(Role::User, "hi")],
            "chat-uuid",
            "request-uuid",
            Some(SOCKET_SID.into()),
        );
        let v = req.to_value().unwrap();
        // rule 3: these exact names MUST be present.
        assert_eq!(v["chat_id"], "chat-uuid");
        assert_eq!(v["id"], "request-uuid");
        assert_eq!(v["session_id"], SOCKET_SID);
        assert_eq!(v["stream"], true);
        assert_eq!(v["model"], "qwen3.8-flash");
        assert_eq!(v["messages"][0]["role"], "user");
        assert_eq!(v["messages"][0]["content"], "hi");
        // and no camelCase impostors
        assert!(v.get("chatId").is_none());
        assert!(v.get("sessionId").is_none());
    }

    #[test]
    fn absent_socket_sid_is_omitted_not_fabricated() {
        let req = CompletionRequest::agentic(
            "qwen3.8-flash",
            vec![ChatMessage::new(Role::User, "hi")],
            "chat-uuid",
            "request-uuid",
            None,
        );
        let v = req.to_value().unwrap();
        // Vendor: `session_id: undefined` → key absent. Never null, never "",
        // never a synthesized UUID/placeholder.
        assert!(
            v.get("session_id").is_none(),
            "session_id must be omitted when no socket.io sid exists: {v}"
        );
        assert!(!v.to_string().contains("session_id"));
        // Rule 3 quad minus the unavailable sid still serialized; stream hard-forced.
        assert_eq!(v["chat_id"], "chat-uuid");
        assert_eq!(v["id"], "request-uuid");
        assert_eq!(v["stream"], true);
        // `req.session_id` itself stays None — nothing was back-filled.
        assert!(req.session_id.is_none());
    }

    #[test]
    fn caller_supplied_socket_sid_is_preserved_on_the_struct() {
        let req = CompletionRequest::agentic("m", vec![], "c", "i", Some(SOCKET_SID.into()));
        assert_eq!(req.session_id.as_deref(), Some(SOCKET_SID));
        // Verbatim, including an engine.io-style value that is not a UUID.
        assert_eq!(
            serde_json::to_value(&req).unwrap()["session_id"],
            SOCKET_SID
        );
    }

    #[test]
    fn stream_false_is_serialized_as_true() {
        let mut req = CompletionRequest::agentic(
            "m",
            vec![ChatMessage::new(Role::User, "hi")],
            "c",
            "i",
            None,
        );
        req.stream = false;
        assert_eq!(req.to_value().unwrap()["stream"], true);
        let direct = serde_json::to_value(&req).unwrap();
        assert_eq!(direct["stream"], true);
    }

    #[test]
    fn parse_sse_lines_handles_multi_chunk_fixture() {
        let buf = concat!(
            ": keep-alive comment\n",
            "\n",
            "data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"role\":\"assistant\",\"content\":\"Hel\"}}]}\n",
            "\n",
            "data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}\n",
            "\n",
            "data: {\"id\":\"c1\",\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n",
            "\n",
            "data: [DONE]\n",
            "\n",
        );
        let items = parse_sse_lines(buf);
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].clone().chunk_text(), "Hel");
        assert_eq!(items[1].clone().chunk_text(), "lo");
        assert!(matches!(&items[2], SseItem::Chunk(c) if c.is_finished()));
        assert_eq!(items[3], SseItem::Done);
    }

    #[test]
    fn parser_buffers_partial_lines_and_split_json() {
        let mut p = SseParser::new();
        assert_eq!(p.push("data: {\"id\":\"x\",\"choi"), Vec::new());
        assert_eq!(p.push("ces\":[{\"delta\":{\"content\":\"par"), Vec::new());
        let items = p.push("tial\"}}]}\n");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].clone().chunk_text(), "partial");
        // newline-less tail only flushes on finish
        assert_eq!(p.push("data: [DONE]"), Vec::new());
        let tail = p.finish();
        assert_eq!(tail, vec![SseItem::Done]);
    }

    #[test]
    fn malformed_data_line_surfaces_without_killing_parse() {
        let items = parse_sse_lines("data: not json\n");
        assert_eq!(items, vec![SseItem::Malformed("not json".into())]);
    }

    #[test]
    fn chunk_delta_text_concatenates_choices() {
        let chunk: ChatChunk = serde_json::from_value(json!({
            "id": "c", "choices": [
                {"delta": {"content": "a"}},
                {"delta": {"content": "b"}}
            ]
        }))
        .unwrap();
        assert_eq!(chunk.delta_text(), "ab");
        assert!(!chunk.is_finished());
    }

    #[test]
    fn transport_request_targets_completions_path() {
        let req = CompletionRequest::agentic("m", vec![], "c", "i", None);
        let t = req.transport_request(AuthSource::Anonymous).unwrap();
        assert_eq!(t.method, HttpMethod::Post);
        assert_eq!(t.path, COMPLETIONS_PATH);
    }

    // ── new-chat wire shape tests ───────────────────────────────────────────

    #[test]
    fn agentic_new_chat_serializes_parent_id_null_and_omits_chat_id() {
        let req = CompletionRequest::agentic_new_chat(
            "qwen3.8-flash",
            vec![ChatMessage::new(Role::User, "hello")],
            "request-uuid",
            Some(SOCKET_SID.into()),
        );
        let v = req.to_value().unwrap();
        // New-chat path: parent_id is null, chat_id is absent.
        assert_eq!(v["parent_id"], serde_json::Value::Null);
        assert!(
            v.get("chat_id").is_none(),
            "chat_id must be absent for new chat"
        );
        // Fields that are always present:
        assert_eq!(v["model"], "qwen3.8-flash");
        assert_eq!(v["id"], "request-uuid");
        assert_eq!(v["session_id"], SOCKET_SID);
        assert_eq!(v["stream"], true);
        assert_eq!(v["messages"][0]["role"], "user");
        assert_eq!(v["messages"][0]["content"], "hello");
        // No camelCase impostors.
        assert!(v.get("chatId").is_none());
        assert!(v.get("parentId").is_none());
    }

    #[test]
    fn agentic_new_chat_without_socket_sid_omits_both_session_id_and_chat_id() {
        let req = CompletionRequest::agentic_new_chat(
            "m",
            vec![ChatMessage::new(Role::User, "hi")],
            "request-uuid",
            None,
        );
        let v = req.to_value().unwrap();
        assert_eq!(v["parent_id"], serde_json::Value::Null);
        assert!(v.get("chat_id").is_none());
        assert!(v.get("session_id").is_none());
        assert!(!v.to_string().contains("session_id"));
        assert!(!v.to_string().contains("chat_id"));
        assert_eq!(v["id"], "request-uuid");
        assert_eq!(v["stream"], true);
    }

    #[test]
    fn agentic_new_chat_preserves_id_and_stream_invariants() {
        let req = CompletionRequest::agentic_new_chat(
            "m",
            vec![ChatMessage::new(Role::User, "hi")],
            "req-id",
            None,
        );
        let v = req.to_value().unwrap();
        // id is always present for the assistant message node.
        assert_eq!(v["id"], "req-id");
        // stream is always true regardless of struct field value.
        assert_eq!(v["stream"], true);
        // parent_id is null for new chat.
        assert_eq!(v["parent_id"], serde_json::Value::Null);
    }

    #[test]
    fn agentic_existing_chat_quad_unchanged_by_new_chat_addition() {
        // The existing agentic() constructor must still produce the exact
        // wire shape it always did: chat_id present, no parent_id.
        let req = CompletionRequest::agentic(
            "qwen3.8-flash",
            vec![ChatMessage::new(Role::User, "hi")],
            "chat-uuid",
            "request-uuid",
            Some(SOCKET_SID.into()),
        );
        let v = req.to_value().unwrap();
        assert_eq!(v["chat_id"], "chat-uuid");
        assert_eq!(v["id"], "request-uuid");
        assert_eq!(v["session_id"], SOCKET_SID);
        assert_eq!(v["stream"], true);
        // parent_id must be absent — existing chat path never sends it.
        assert!(
            v.get("parent_id").is_none(),
            "parent_id must be absent for existing chats"
        );
        assert!(!v.to_string().contains("parent_id"));
    }

    #[test]
    fn agentic_new_chat_transport_request_targets_completions_path() {
        let req = CompletionRequest::agentic_new_chat("m", vec![], "i", None);
        let t = req.transport_request(AuthSource::Anonymous).unwrap();
        assert_eq!(t.method, HttpMethod::Post);
        assert_eq!(t.path, COMPLETIONS_PATH);
    }

    /// Scripted chunked-stream mock (A20): one SSE chunk carrying `[DONE]`
    /// plus a trailing chunk that must never be polled.
    fn done_stream_mock() -> Arc<MockTransport> {
        let mock = Arc::new(MockTransport::new());
        mock.canned_stream(
            HttpMethod::Post,
            COMPLETIONS_PATH,
            200,
            vec![
                b"data: {\"choices\":[{\"delta\":{\"content\":\"done\"}}]}\n\ndata: [DONE]\n\n"
                    .to_vec(),
                b"data: {\"choices\":[{\"delta\":{\"content\":\"after-done\"}}]}\n\n".to_vec(),
            ],
        );
        mock
    }

    #[tokio::test]
    async fn done_terminates_stream_without_further_transport_poll() {
        let mock = done_stream_mock();
        let req = CompletionRequest::agentic(
            "m",
            vec![ChatMessage::new(Role::User, "hi")],
            "chat-1",
            "req-1",
            Some(SOCKET_SID.into()),
        );
        let items: Vec<SseItem> = stream_sse_with(mock.clone(), session_auth(), req)
            .filter_map(|r| async move { r.ok() })
            .collect()
            .await;
        assert_eq!(items.len(), 2, "chunk + Done only: {items:?}");
        assert_eq!(items[0].clone().chunk_text(), "done");
        assert_eq!(items[1], SseItem::Done);
        assert_eq!(mock.call_count(), 1);
        assert_eq!(
            mock.stream_polls(),
            1,
            "transport must not be polled again after [DONE]"
        );
    }

    #[tokio::test]
    async fn agentic_new_chat_stream_terminates_on_done() {
        let mock = done_stream_mock();
        let req = CompletionRequest::agentic_new_chat(
            "m",
            vec![ChatMessage::new(Role::User, "hi")],
            "req-1",
            None,
        );
        let items: Vec<SseItem> = stream_sse_with(mock.clone(), session_auth(), req)
            .filter_map(|r| async move { r.ok() })
            .collect()
            .await;
        assert_eq!(items.len(), 2, "chunk + Done only: {items:?}");
        assert_eq!(items[0].clone().chunk_text(), "done");
        assert_eq!(items[1], SseItem::Done);
        assert_eq!(mock.call_count(), 1);
        assert_eq!(
            mock.stream_polls(),
            1,
            "transport must not be polled again after [DONE]"
        );
        // Verify new-chat wire shape on the recorded body.
        let (_, body) = mock.last_body().unwrap();
        let body = body.unwrap();
        assert_eq!(body["parent_id"], serde_json::Value::Null);
        assert!(body.get("chat_id").is_none());
        assert_eq!(body["id"], "req-1");
        assert_eq!(body["stream"], true);
    }

    /// One-shot streaming mock whose single chunk completes the stream.
    fn ok_stream_mock() -> Arc<MockTransport> {
        let mock = Arc::new(MockTransport::new());
        mock.canned_stream(
            HttpMethod::Post,
            COMPLETIONS_PATH,
            200,
            vec![
                b"data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\ndata: [DONE]\n\n"
                    .to_vec(),
            ],
        );
        mock
    }

    #[tokio::test]
    async fn completion_stream_passes_caller_socket_sid_verbatim() {
        let mock = ok_stream_mock();
        let req = CompletionRequest::agentic(
            "m",
            vec![ChatMessage::new(Role::User, "hi")],
            "chat-1",
            "req-1",
            Some(SOCKET_SID.into()),
        );
        let text: String = stream_sse(mock.clone(), session_auth(), req)
            .map(|r| r.unwrap().delta_text())
            .collect::<Vec<_>>()
            .await
            .concat();
        assert_eq!(text, "ok");
        let (_, body) = mock.last_body().unwrap();
        let body = body.unwrap();
        // The caller's socket.io sid reaches the wire untouched. In
        // particular it is NOT replaced by the credentials'
        // PKCE auth-session id ("session-real").
        assert_eq!(body["session_id"], SOCKET_SID);
        assert_ne!(body["session_id"], "session-real");
        assert_eq!(body["chat_id"], "chat-1");
        assert_eq!(body["id"], "req-1");
        assert_eq!(body["stream"], true);
    }

    #[tokio::test]
    async fn completion_stream_without_socket_sid_omits_session_id() {
        let mock = ok_stream_mock();
        let req = CompletionRequest::agentic(
            "m",
            vec![ChatMessage::new(Role::User, "hi")],
            "chat-1",
            "req-1",
            None,
        );
        let text: String = stream_sse(mock.clone(), session_auth(), req)
            .map(|r| r.unwrap().delta_text())
            .collect::<Vec<_>>()
            .await
            .concat();
        assert_eq!(text, "ok");
        let (_, body) = mock.last_body().unwrap();
        let body = body.unwrap();
        // No sid yet (Lane 1.1): the key is absent — the PKCE auth-session id
        // is NOT smuggled in as a stand-in.
        assert!(body.get("session_id").is_none(), "{body}");
        assert_eq!(body["chat_id"], "chat-1");
        assert_eq!(body["id"], "req-1");
        assert_eq!(body["stream"], true);
    }

    #[tokio::test]
    async fn chunk_boundaries_splitting_utf8_and_json_decode_cleanly() {
        let mock = Arc::new(MockTransport::new());
        // "🚀" = F0 9F 9A 80 and "é" = C3 A9 are each split across chunk
        // boundaries; the JSON token `content` is split as well.
        mock.canned_stream(
            HttpMethod::Post,
            COMPLETIONS_PATH,
            200,
            vec![
                b"data: {\"choices\":[{\"delta\":{\"cont".to_vec(),
                b"ent\":\"\xF0\x9F".to_vec(),
                b"\x9A\x80\xC3".to_vec(),
                b"\xA9\"}}]}\n\ndata: [DONE]\n\n".to_vec(),
            ],
        );
        let req = CompletionRequest::agentic("m", vec![], "c", "i", None);
        let text: String = stream_sse(mock.clone(), session_auth(), req)
            .map(|r| r.unwrap().delta_text())
            .collect::<Vec<_>>()
            .await
            .concat();
        assert_eq!(text, "🚀é");
        assert_eq!(mock.stream_polls(), 4);
    }

    #[tokio::test]
    async fn api_key_and_anonymous_never_reach_transport() {
        for auth in [AuthSource::ApiKey("sk-test".into()), AuthSource::Anonymous] {
            let mock = Arc::new(MockTransport::new());
            mock.canned_stream(
                HttpMethod::Post,
                COMPLETIONS_PATH,
                200,
                vec![b"data: [DONE]\n\n".to_vec()],
            );
            let req = CompletionRequest::agentic(
                "m",
                vec![ChatMessage::new(Role::User, "hi")],
                "chat-1",
                "req-1",
                // Even with a sid, an API-key/anonymous credential never
                // reaches the transport (rule 2).
                Some(SOCKET_SID.into()),
            );
            let items: Vec<Result<SseItem, OwuiError>> =
                stream_sse_with(mock.clone(), auth, req).collect().await;
            assert_eq!(items.len(), 1);
            match &items[0] {
                Err(OwuiError::NotConfigured(msg)) => {
                    assert!(
                        msg.contains("PKCE session required — run dokk login"),
                        "{msg}"
                    );
                }
                other => panic!("expected NotConfigured, got {other:?}"),
            }
            assert_eq!(mock.call_count(), 0);
        }
    }

    #[tokio::test]
    async fn session_with_empty_session_id_is_rejected() {
        let mock = Arc::new(MockTransport::new());
        let auth = AuthSource::Session(SessionTokens {
            session_id: String::new(),
            access_token: "t".into(),
            refresh_token: None,
            expires_at_unix_ms: i64::MAX,
            refresh_expires_at_unix_ms: i64::MAX,
        });
        let req = CompletionRequest::agentic("m", vec![], "c", "i", None);
        let items: Vec<_> = stream_sse_with(mock.clone(), auth, req).collect().await;
        assert!(matches!(
            items.as_slice(),
            [Err(OwuiError::NotConfigured(_))]
        ));
        assert_eq!(mock.call_count(), 0);
    }

    impl SseItem {
        fn chunk_text(self) -> String {
            match self {
                Self::Chunk(c) => c.delta_text(),
                other => panic!("expected chunk, got {other:?}"),
            }
        }
    }
}
