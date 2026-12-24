#![allow(missing_docs, clippy::doc_markdown)]
use serde::{Deserialize, Serialize};

/// Chat list item — matches ChatTitleIdResponse from the vendor contract.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatListItem {
    pub id: String,
    pub title: String,
    pub updated_at: i64,
    pub created_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_read_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub pending_approval: bool,
    #[serde(default)]
    pub archived: bool,
}

/// Full chat response (ChatResponse / ChatAccessResponse from vendor).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub id: String,
    pub user_id: String,
    pub title: String,
    pub chat: serde_json::Value,
    pub updated_at: i64,
    pub created_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub share_id: Option<String>,
    #[serde(default)]
    pub archived: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pinned: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_message_id: Option<String>,
}

/// Body for creating a new chat (ChatForm from vendor).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateChatRequest {
    pub chat: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<String>,
}

/// Body for updating a chat (POST /{id}).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateChatRequest {
    pub chat: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// Body for moving a chat to a folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoveToFolderRequest {
    pub folder_id: Option<String>,
}

/// Body for updating chat params.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateParamsRequest {
    #[serde(flatten)]
    pub params: serde_json::Value,
}

/// Body for updating chat tag color.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateTagRequest {
    pub name: String,
    pub color: String,
}

/// Child chat entry (subagent, process, timer).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatChildResponse {
    pub id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub child_type: String,
    pub status: String,
    pub created_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_at: Option<i64>,
}

/// Chat history message node for the DAG response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryMessage {
    pub id: String,
    #[serde(rename = "parentId", skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    #[serde(rename = "childrenIds", default)]
    pub children_ids: Vec<String>,
    pub role: String,
    pub content: serde_json::Value,
    #[serde(default)]
    pub timestamp: i64,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub done: Option<bool>,
}

/// The chat.history DAG structure.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryResponse {
    #[serde(rename = "currentId")]
    pub current_id: Option<String>,
    #[serde(rename = "messages")]
    pub messages: std::collections::HashMap<String, HistoryMessage>,
}
