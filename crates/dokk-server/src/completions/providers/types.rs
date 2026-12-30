//! Normalised provider wire types: request, message, delta, error.
//! Grounded in the OWUI v0.14.3 completions contract slice
//! (`docs/api/domains/completions.json`) and the Dokk client SSE parser
//! (`crates/dokk-client/src/completions/sse_parser.rs`).

use serde::{Deserialize, Serialize};

/// Normalised provider request — independent of any specific provider API shape.
#[derive(Debug, Clone)]
pub struct ProviderRequest {
    /// Target model id as known to the provider (e.g. "gpt-4", "llama3").
    pub model: String,
    /// Conversation context messages.
    pub messages: Vec<ProviderMessage>,
    /// Tool schemas exposed to the model (empty = no tools).
    pub tools: Vec<ToolSchema>,
    /// Tool-choice policy ("auto" | "none" | a specific tool name).
    pub tool_choice: Option<String>,
}

/// One message in a provider request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderMessage {
    pub role: String,
    pub content: String,
    /// Assistant tool calls (role = "assistant" with `tool_calls`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    /// Tool result message (role = "tool").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

/// A tool schema exposed to the model (`OpenAI` `tools` array entry).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSchema {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// One accumulated tool call (after stream deltas are assembled).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

/// A streaming tool-call delta.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolCallDelta {
    pub index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<String>,
}

/// One streaming delta from a provider.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Delta {
    /// Role, typically present only on the first delta.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Incremental text content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Streaming tool-call deltas (empty when no tool call is in flight).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCallDelta>,
    /// Finish reason on the terminal delta.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
}

/// Token usage reported by the provider.
#[derive(Debug, Clone, Serialize)]
pub struct Usage {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completion_tokens: Option<u32>,
}

/// A model as reported by a provider's model-list operation.
#[derive(Debug, Clone)]
pub struct ProviderModel {
    pub id: String,
    pub name: String,
}

/// Provider-level error.
#[derive(Debug)]
pub enum ProviderError {
    /// HTTP-level failure from the upstream provider.
    Http { status: u16, body: String },
    /// The response could not be parsed into deltas.
    InvalidResponse(String),
    /// The upstream model was not found.
    ModelNotFound(String),
    /// The provider is not configured (missing API key / base URL).
    NotConfigured(String),
    /// Generic upstream error.
    Upstream(String),
}

impl std::fmt::Display for ProviderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Http { status, body } => write!(f, "HTTP {status}: {body}"),
            Self::InvalidResponse(m) => write!(f, "invalid response: {m}"),
            Self::ModelNotFound(m) => write!(f, "model not found: {m}"),
            Self::NotConfigured(m) => write!(f, "not configured: {m}"),
            Self::Upstream(m) => write!(f, "upstream error: {m}"),
        }
    }
}

impl std::error::Error for ProviderError {}

impl Delta {
    /// Create a content-only delta.
    #[must_use]
    pub fn content(text: impl Into<String>) -> Self {
        Self {
            content: Some(text.into()),
            ..Default::default()
        }
    }

    /// Create a terminal delta with a finish reason.
    #[must_use]
    pub fn finish(reason: impl Into<String>) -> Self {
        Self {
            finish_reason: Some(reason.into()),
            ..Default::default()
        }
    }
}
