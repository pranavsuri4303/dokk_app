//! Completion request/response types — `CompletionRequest`, SSE chunk types (contract rule 3).

use serde::ser::SerializeStruct as _;
use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::transport::TransportRequest;

/// Wire path for completions.
pub const COMPLETIONS_PATH: &str = "/api/chat/completions";

/// Message role on the completion wire.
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
///
/// `stream` is enforced to `true` in serialization. `session_id` is the
/// caller-supplied socket.io `sid` — never derived from credentials and never
/// fabricated (rule 2/3). Use [`CompletionRequest::agentic`] for existing chats,
/// [`CompletionRequest::agentic_new_chat`] for new-conversation path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionRequest {
    /// Model id from `GET /api/v1/models`.
    pub model: String,
    /// Conversation context (flattened DAG + new prompt).
    pub messages: Vec<ChatMessage>,
    /// Persisted chat uuid. `Some` for existing chats; `None` for the
    /// vendor-native new-chat path (server assigns one).
    pub chat_id: Option<String>,
    /// Fresh uuid per request.
    pub id: String,
    /// Socket.io connection id (`sid`). `None` omits the field on the wire
    /// (vendor-faithful while disconnected). Not the PKCE auth-session id.
    pub session_id: Option<String>,
    /// DAG-branch intent. `None` → existing-chat path; `Some(None)` →
    /// new-chat path (serializes `parent_id: null`). Set by constructors.
    pub parent_id: Option<Option<String>>,
    /// Must be `true`; serialization always emits `true` regardless.
    pub stream: bool,
}

impl Serialize for CompletionRequest {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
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
            state.serialize_field("chat_id", &self.chat_id)?;
        }
        if let Some(sid) = &self.session_id {
            state.serialize_field("session_id", sid)?;
        }
        if let Some(parent) = &self.parent_id {
            state.serialize_field("parent_id", parent)?;
        }
        // A25: `stream: false` is not representable on the wire.
        state.serialize_field("stream", &true)?;
        state.end()
    }
}

impl CompletionRequest {
    /// Existing-chat request with `stream: true`. Requires a PKCE session credential.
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

    /// New-chat request using the vendor-native flow (sends `parent_id: null`,
    /// omits `chat_id`; server assigns one).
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

    /// The wire JSON.
    ///
    /// # Errors
    ///
    /// Only if serde itself fails (unreachable for these types).
    pub fn to_value(&self) -> Result<serde_json::Value, DokkClientError> {
        serde_json::to_value(self).map_err(DokkClientError::from)
    }

    /// Build the transport request for this completion.
    ///
    /// # Errors
    ///
    /// See [`CompletionRequest::to_value`].
    pub fn transport_request(&self, auth: AuthSource) -> Result<TransportRequest, DokkClientError> {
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
    /// Finish reason on the final chunk (absent earlier).
    #[serde(default)]
    pub finish_reason: Option<String>,
}

/// One SSE `data:` payload from the completion stream.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ChatChunk {
    /// Chunk id.
    #[serde(default)]
    pub id: String,
    /// Choices carried by this chunk.
    #[serde(default)]
    pub choices: Vec<ChunkChoice>,
}

impl ChatChunk {
    /// Concatenated text of every delta in this chunk.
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
    /// A `data:` line that is not valid JSON nor `[DONE]`.
    Malformed(String),
}
