//! Wire types for the chats domain. Rule 1: the chat document carries
//! a UUID-keyed history DAG; flattening lives in [`crate::chats`].

#![allow(missing_docs)]

use serde::{Deserialize, Serialize};

/// Path prefix for the chats API (vendor `routers/chats.py`).
pub const CHATS_PATH: &str = "/api/v1/chats/";

/// Row of `GET /api/v1/chats/` — vendor `ChatTitleIdResponse`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatListEntry {
    pub id: String,
    #[serde(default)]
    pub title: String,
    /// Unix **seconds**; convert to milliseconds at the FFI boundary.
    #[serde(default)]
    pub updated_at: i64,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub last_read_at: Option<i64>,
    #[serde(default)]
    pub snippet: Option<String>,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub pending_approval: bool,
    #[serde(default)]
    pub archived: bool,
}

/// Body of `POST /api/v1/chats/new` and `POST /api/v1/chats/{id}` —
/// vendor `ChatForm`. `chat` is required; the rest are optional.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatForm {
    pub chat: serde_json::Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variables: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
}

/// Row from `GET /api/v1/chats/{id}/children` — vendor `ChatChildResponse`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatChild {
    pub id: String,
    pub title: String,
    pub r#type: String,
    pub status: String,
    pub created_at: i64,
    #[serde(default)]
    pub due_at: Option<i64>,
}

/// Sort order for chat listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDir {
    Desc,
    Asc,
}

impl SortDir {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Desc => "desc",
            Self::Asc => "asc",
        }
    }
}

/// Chat status filter for listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatStatus {
    Active,
    Archived,
    All,
}

impl ChatStatus {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
            Self::All => "all",
        }
    }
}
