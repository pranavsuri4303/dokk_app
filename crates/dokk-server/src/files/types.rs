//! Request/response types for the files slice (`docs/api/domains/files.json`).
#![allow(missing_docs)]
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::store::{ContentStatus, FileRecord};

#[derive(Debug, Deserialize)]
pub struct UploadQuery {
    pub process: Option<bool>,
    pub process_in_background: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub page: Option<i64>,
    pub content: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub filename: String,
    pub content: Option<bool>,
    pub skip: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct UserSearchQuery {
    pub filename: Option<String>,
    pub content: Option<bool>,
    pub skip: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct ProcessStatusQuery {
    pub stream: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct RenameRequest {
    pub filename: String,
}

/// Vendor `File.data` shape: `{status, error?}` (`routers/files.py:565`, `:367`, `:376`).
#[derive(Debug, Serialize)]
pub struct FileDataResponse {
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Vendor `FileModelResponse` (`models/files.py:77-89`); timestamps Unix SECONDS.
#[derive(Debug, Serialize)]
pub struct FileResponse {
    pub id: Uuid,
    pub user_id: Uuid,
    pub hash: Option<String>,
    pub filename: String,
    pub data: Option<FileDataResponse>,
    pub meta: Option<Value>,
    pub created_at: i64,
    pub updated_at: Option<i64>,
}

/// The failure text lives in `meta.error` (vendor `data.error`).
pub(crate) fn error_of(record: &FileRecord) -> Option<String> {
    if record.content_status != ContentStatus::Error {
        return None;
    }
    record
        .meta
        .as_ref()
        .and_then(|m| m.get("error"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

impl FileResponse {
    /// `with_content = false` reproduces the vendor `content=false` omission
    /// (`data: null`, `models/files.py:320-322`).
    #[must_use]
    pub fn from_record(record: &FileRecord, with_content: bool) -> Self {
        let data = with_content.then(|| FileDataResponse {
            status: record.content_status.wire(),
            error: error_of(record),
        });
        Self {
            id: record.id,
            user_id: record.user_id,
            hash: record.hash.clone(),
            filename: record.filename.clone(),
            data,
            meta: record.meta.clone(),
            created_at: record.created_at.timestamp(),
            updated_at: Some(record.updated_at.timestamp()),
        }
    }
}

/// Upload response: `FileModelResponse` plus `status: true` when processed
/// (`routers/files.py:599`; absent on the `process=false` path, `:614`).
#[derive(Debug, Serialize)]
pub struct UploadResponse {
    #[serde(flatten)]
    pub file: FileResponse,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<bool>,
}

/// `GET /api/v1/files/` — vendor `FileListResponse` (`models/files.py:100-102`).
#[derive(Debug, Serialize)]
pub struct FileListResponse {
    pub items: Vec<FileResponse>,
    pub total: i64,
}

/// `GET /api/v1/files/{id}` — `FileModel` dump + `full_text` (`routers/files.py:762`).
#[derive(Debug, Serialize)]
pub struct FileDetailResponse {
    #[serde(flatten)]
    pub file: FileResponse,
    pub path: Option<String>,
    pub full_text: bool,
}

/// `GET /api/v1/files/{id}/process/status` body (`routers/files.py:823`).
#[derive(Debug, Serialize)]
pub struct ProcessStatusResponse {
    pub status: &'static str,
    pub error: Option<String>,
}

impl ProcessStatusResponse {
    #[must_use]
    pub fn from_record(record: &FileRecord) -> Self {
        Self {
            status: record.content_status.wire(),
            error: error_of(record),
        }
    }
}

/// Delete routes' plain `{message}` body (`routers/files.py:735`, `:1210`).
#[derive(Debug, Serialize)]
pub struct MessageResponse {
    pub message: &'static str,
}
