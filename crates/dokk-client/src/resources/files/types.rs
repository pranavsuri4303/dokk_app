//! Wire types for the `files` domain.
//!
//! All timestamps are Unix **seconds** (`models/files.py:86-87`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Extracted content and status embedded in `FileModel.data`.
/// Vendor `FileData` (`models/files.py:27-32`). status: pending|processing|completed|failed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct FileData {
    pub status: String,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
}

/// One file row — vendor `FileModelResponse` (`models/files.py:77-89`).
/// Timestamps are Unix **seconds**.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct FileModel {
    pub id: String,
    pub user_id: String,
    #[serde(default)]
    pub hash: Option<String>,
    pub filename: String,
    /// Null when `content=false` was requested.
    #[serde(default)]
    pub data: Option<FileData>,
    /// `{name?, content_type?, size?}` + extra='allow'. Content key is stripped by the server.
    #[serde(default)]
    pub meta: Option<Value>,
    /// Unix **seconds**.
    pub created_at: i64,
    /// Unix **seconds**; null for legacy rows (`models/files.py:87`).
    #[serde(default)]
    pub updated_at: Option<i64>,
}

/// Upload response: `FileModel` fields plus observed extras `status` and `path`
/// (pydantic extra='allow', `routers/files.py:599`, `models/files.py:89`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct FileUploadResponse {
    #[serde(flatten)]
    pub file: FileModel,
    /// `true` when `process=true` and processing ran inline.
    #[serde(default)]
    pub status: Option<bool>,
    /// Storage path; null in Dokk (bytes stored in `files.blob`, not FS).
    #[serde(default)]
    pub path: Option<String>,
}

/// `GET /api/v1/files/` response — vendor `FileListResponse` (`models/files.py:100-102`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct FileListResponse {
    pub items: Vec<FileModel>,
    pub total: i64,
}

/// `GET /api/v1/files/{id}` response: `FileModel` dump + `full_text`.
/// No `response_model` declared; `routers/files.py:762`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct FileDetailResponse {
    #[serde(flatten)]
    pub file: FileModel,
    /// Storage path; null in Dokk.
    #[serde(default)]
    pub path: Option<String>,
    /// `0 < len(data.content) <= rag.full_context_char_threshold` (`retrieval/utils.py:1445-1450`).
    pub full_text: bool,
}

/// `GET /api/v1/files/{id}/process/status` response (`routers/files.py:823`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct FileProcessStatus {
    pub status: String,
    #[serde(default)]
    pub error: Option<String>,
}

/// `GET .../data/content` and `POST .../data/content/update` response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct FileContentResponse {
    pub content: String,
}

/// Delete-route `{message}` response (`routers/files.py:735`, `:1210`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct FileMessageResponse {
    pub message: String,
}
