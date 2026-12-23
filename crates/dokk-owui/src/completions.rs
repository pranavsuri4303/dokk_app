//! Chat completions (contract rule 3) and the SSE delta parser.
//!
//! `POST /api/chat/completions` MUST include `chat_id`, `id`, `session_id`,
//! and `stream: true`. That exact quad is what makes `Open WebUI` run its own
//! server-side agentic loop (MCP / RAG / open-terminal / subagents) — Dokk
//! never orchestrates tools client-side. The field names `chat_id` and
//! `session_id` are **`snake_case` on the wire**; that is the contract, not an
//! oversight.

use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::error::OwuiError;
use crate::transport::{HttpMethod, Transport, TransportRequest};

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
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CompletionRequest {
    /// Model id selected from `GET /api/v1/models`.
    pub model: String,
    /// Conversation context for the request.
    pub messages: Vec<ChatMessage>,
    /// Persisted chat uuid — required so the server owns history (rule 3).
    pub chat_id: String,
    /// Fresh uuid per request.
    pub id: String,
    /// Stable uuid for the client session.
    pub session_id: String,
    /// Must be `true` for the agentic loop; `false` yields no stream deltas.
    pub stream: bool,
}

impl CompletionRequest {
    /// Construct the mandatory agentic-loop request with `stream: true`.
    #[must_use]
    pub fn agentic(
        model: impl Into<String>,
        messages: Vec<ChatMessage>,
        chat_id: impl Into<String>,
        id: impl Into<String>,
        session_id: impl Into<String>,
    ) -> Self {
        Self {
            model: model.into(),
            messages,
            chat_id: chat_id.into(),
            id: id.into(),
            session_id: session_id.into(),
            stream: true,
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
        Ok(TransportRequest {
            method: HttpMethod::Post,
            path: COMPLETIONS_PATH.to_string(),
            body: Some(self.to_value()?),
            auth,
        })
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
/// Rule 3: the request must carry `chat_id`, `id`, `session_id`,
/// `stream: true`. Use [`stream_sse_with`] when you need to observe malformed
/// lines; this variant drops them.
///
/// The stream ends on `data: [DONE]` or when the transport closes.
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

/// Like [`stream_sse`] but yields every parsed [`SseItem`] plus transport errors.
///
/// Bytes are decoded incrementally: a chunk boundary may split an SSE line or
/// even a multibyte UTF-8 character, and neither corrupts the output.
pub fn stream_sse_with(
    transport: std::sync::Arc<dyn Transport>,
    auth: AuthSource,
    req: CompletionRequest,
) -> futures::stream::BoxStream<'static, Result<SseItem, OwuiError>> {
    use futures::stream::unfold;
    use futures::StreamExt as _;

    struct State {
        transport: std::sync::Arc<dyn Transport>,
        auth: Option<AuthSource>,
        req: Option<CompletionRequest>,
        bytes: Option<crate::transport::ByteStream>,
        queued: std::collections::VecDeque<SseItem>,
        undecoded: Vec<u8>,
        parser: SseParser,
        finished: bool,
    }

    unfold(
        State {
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
                // Phase 1: connect (once).
                if s.bytes.is_none() && s.req.is_some() {
                    let req = s.req.take().unwrap_or_else(|| unreachable!("checked"));
                    let auth = s.auth.take().unwrap_or(AuthSource::Anonymous);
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
                        let mut items = items.into_iter();
                        if let Some(first) = items.next() {
                            s.queued.extend(items);
                            return Some((Ok(first), s));
                        }
                    }
                    Some(Err(e)) => {
                        s.finished = true;
                        return Some((Err(e), s));
                    }
                    None => {
                        // Transport closed: flush any unterminated final line.
                        s.queued.extend(s.parser.finish());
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
    use crate::transport::HttpMethod;
    use serde_json::json;

    #[test]
    fn completion_request_wire_field_names_are_snake_case() {
        let req = CompletionRequest::agentic(
            "qwen3.8-flash",
            vec![ChatMessage::new(Role::User, "hi")],
            "chat-uuid",
            "request-uuid",
            "session-uuid",
        );
        let v = req.to_value().unwrap();
        // rule 3: these exact names MUST be present.
        assert_eq!(v["chat_id"], "chat-uuid");
        assert_eq!(v["id"], "request-uuid");
        assert_eq!(v["session_id"], "session-uuid");
        assert_eq!(v["stream"], true);
        assert_eq!(v["model"], "qwen3.8-flash");
        assert_eq!(v["messages"][0]["role"], "user");
        assert_eq!(v["messages"][0]["content"], "hi");
        // and no camelCase impostors
        assert!(v.get("chatId").is_none());
        assert!(v.get("sessionId").is_none());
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
        let req = CompletionRequest::agentic("m", vec![], "c", "i", "s");
        let t = req.transport_request(AuthSource::Anonymous).unwrap();
        assert_eq!(t.method, HttpMethod::Post);
        assert_eq!(t.path, COMPLETIONS_PATH);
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
