//! Wire types for the `folders` domain.
//!
//! All timestamps in this domain are Unix **seconds**:
//! `created_at` / `updated_at` are written by `int(time.time())` at
//! `models/folders.py:122-123` (insert), `:310`, `:363`, `:383` (updates).

use serde::{Deserialize, Serialize};

/// A flat folder row from `GET /api/v1/folders/` — vendor
/// `FolderNameIdResponse` (`models/folders.py:51-69`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderListEntry {
    pub id: String,
    pub user_id: String,
    pub name: String,
    /// Tree edge; null = root. Missing/cyclic parents are repaired to null.
    #[serde(default)]
    pub parent_id: Option<String>,
    /// Narrowed to `{icon}` only in this view.
    #[serde(default)]
    pub meta: Option<serde_json::Value>,
    /// Extracted from `data` via `machine_id_of`.
    #[serde(default)]
    pub machine_id: Option<String>,
    /// `data.working_directory`.
    #[serde(default)]
    pub directory: Option<String>,
    #[serde(default)]
    pub is_expanded: bool,
    /// Subtree-rolled unread chats for the caller.
    #[serde(default)]
    pub unread_count: i64,
    /// Only set on folders shared with/by the user.
    #[serde(default)]
    pub owner_name: Option<String>,
    #[serde(default)]
    pub write_access: bool,
    /// Unix **seconds**.
    pub created_at: i64,
    /// Unix **seconds**.
    pub updated_at: i64,
}

/// A full folder row — vendor `FolderModel` (`models/folders.py:36-48`).
/// Returned verbatim by `POST /`, `POST /{id}/update`, `/update/parent`,
/// `/update/expanded`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    pub user_id: String,
    pub name: String,
    #[serde(default)]
    pub items: Option<serde_json::Value>,
    #[serde(default)]
    pub meta: Option<serde_json::Value>,
    /// Merged on update, never replaced.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    #[serde(default)]
    pub is_expanded: bool,
    /// Unix **seconds**.
    pub created_at: i64,
    /// Unix **seconds**.
    pub updated_at: i64,
}

/// `GET /api/v1/folders/{id}` — `FolderModel` + `access_grants` + `write_access`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderResponse {
    #[serde(flatten)]
    pub folder: Folder,
    #[serde(default)]
    pub access_grants: Vec<serde_json::Value>,
    #[serde(default)]
    pub write_access: bool,
}

/// One active folder row from `GET /api/v1/folders/active`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveFolder {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub machine_id: Option<String>,
    #[serde(default)]
    pub directory: Option<String>,
    #[serde(default)]
    pub waiting: bool,
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub terminals: i64,
    #[serde(default)]
    pub ports: Vec<i64>,
    #[serde(default)]
    pub tabs: Vec<String>,
    /// Unix **seconds**; 0 means filtered out.
    #[serde(default)]
    pub updated_at: i64,
}

/// A chat row inside a folder from `GET /{id}/shared/chats`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderChatRow {
    pub id: String,
    pub title: String,
    pub user_id: String,
    /// Unix **seconds**.
    pub updated_at: i64,
    /// Unix **seconds**.
    pub created_at: i64,
    #[serde(default)]
    pub last_read_at: Option<i64>,
    #[serde(default)]
    pub owner_name: String,
    #[serde(default)]
    pub participants: Vec<serde_json::Value>,
    #[serde(default)]
    pub pending_approval: bool,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub readonly: bool,
}

/// Envelope for `GET /{id}/shared/chats` (`total` and `has_more` only present
/// when `page` was sent).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderChatsEnvelope {
    pub chats: Vec<FolderChatRow>,
    pub folder_permission: String,
    #[serde(default)]
    pub total: Option<i64>,
    #[serde(default)]
    pub has_more: Option<bool>,
}

/// `POST /{id}/read` receipt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderReadReceipt {
    pub folder_id: String,
    pub folder_ids: Vec<String>,
    pub updated_count: i64,
    pub folder_unread_counts: serde_json::Value,
}

/// Private view state from `GET /{id}/view`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderView {
    pub state: Option<serde_json::Value>,
    pub revision: i64,
}

/// Status echo from `PATCH /{id}/chats/{chat_id}/status`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderChatStatus {
    pub id: String,
    pub status: Option<String>,
}

/// Priority echo from `PATCH /{id}/chats/{chat_id}/priority`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderChatPriority {
    pub id: String,
    pub priority: Option<String>,
}
