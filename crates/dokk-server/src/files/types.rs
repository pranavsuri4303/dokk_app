//! Request/response types for the files slice (`docs/api/domains/files.json`).
#![allow(missing_docs)]
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::store::files::meta_content;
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

#[derive(Debug, Deserialize)]
pub struct ContentQuery {
    pub attachment: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ContentForm {
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct ContentResponse {
    pub content: String,
}

/// Vendor `File.data` shape: `{status, error?, content?}` (`routers/files.py:565`,
/// `:367`, `:376`, `:847`).
#[derive(Debug, Serialize)]
pub struct FileDataResponse {
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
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

/// Wire meta drops the Dokk-owned `content` key; extraction is exposed as
/// `data.content` (vendor `FileData`, `models/files.py:27`, `:83`).
fn wire_meta(meta: Option<&Value>) -> Option<Value> {
    let Some(Value::Object(map)) = meta else {
        return meta.cloned();
    };
    let mut map = map.clone();
    map.remove("content");
    Some(Value::Object(map))
}

impl FileResponse {
    /// `with_content = false` reproduces the vendor `content=false` omission
    /// (`data: null`, `models/files.py:320-322`).
    #[must_use]
    pub fn from_record(record: &FileRecord, with_content: bool) -> Self {
        let content = with_content
            .then(|| meta_content(record.meta.as_ref()))
            .flatten();
        let data = with_content.then(|| FileDataResponse {
            status: record.content_status.wire(),
            error: error_of(record),
            content,
        });
        Self {
            id: record.id,
            user_id: record.user_id,
            hash: record.hash.clone(),
            filename: record.filename.clone(),
            data,
            meta: wire_meta(record.meta.as_ref()),
            created_at: record.created_at.timestamp(),
            updated_at: Some(record.updated_at.timestamp()),
        }
    }
}

/// Vendor `rag.full_context_char_threshold` default (`config.py:979-993`).
pub const DEFAULT_FULL_TEXT_THRESHOLD: i64 = 50_000;

/// Vendor `is_full_text` (`retrieval/utils.py:1445-1450`): `0 < len <= threshold`.
#[must_use]
pub fn is_full_text(content: Option<&str>, threshold: i64) -> bool {
    content.is_some_and(|c| {
        let len = i64::try_from(c.chars().count()).unwrap_or(i64::MAX);
        len > 0 && len <= threshold
    })
}

/// Parse `rag.full_context_char_threshold`; missing/non-numeric → vendor default.
#[must_use]
pub fn full_text_threshold(value: Option<&Value>) -> i64 {
    let parsed = match value {
        Some(Value::Number(n)) => n.as_i64(),
        Some(Value::String(s)) => s.trim().parse::<i64>().ok(),
        _ => None,
    };
    parsed.unwrap_or(DEFAULT_FULL_TEXT_THRESHOLD)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_text_matches_vendor_threshold_rule() {
        assert!(is_full_text(Some("hello"), DEFAULT_FULL_TEXT_THRESHOLD));
        assert!(is_full_text(Some("hello"), 5));
        assert!(!is_full_text(Some("hello"), 4));
        assert!(!is_full_text(Some(""), DEFAULT_FULL_TEXT_THRESHOLD));
        assert!(!is_full_text(None, DEFAULT_FULL_TEXT_THRESHOLD));
        assert!(!is_full_text(Some("éé"), 1));
        assert!(is_full_text(Some("éé"), 2));
        assert_eq!(
            full_text_threshold(None),
            DEFAULT_FULL_TEXT_THRESHOLD,
            "missing config → vendor default"
        );
        assert_eq!(full_text_threshold(Some(&serde_json::json!(100))), 100);
        assert_eq!(full_text_threshold(Some(&serde_json::json!("250"))), 250);
        assert_eq!(
            full_text_threshold(Some(&serde_json::json!("x"))),
            DEFAULT_FULL_TEXT_THRESHOLD
        );
    }

    #[test]
    fn wire_meta_strips_content_and_data_exposes_it() {
        let record = FileRecord {
            id: Uuid::now_v7(),
            user_id: Uuid::now_v7(),
            hash: None,
            filename: "a.md".into(),
            path: None,
            content_status: ContentStatus::Ready,
            meta: Some(serde_json::json!({"name": "a.md", "content": "# Hi"})),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };
        let view = FileResponse::from_record(&record, true);
        assert_eq!(view.meta.as_ref().unwrap().get("content"), None);
        assert_eq!(view.meta.as_ref().unwrap()["name"], "a.md");
        let data = view.data.unwrap();
        assert_eq!(data.content.as_deref(), Some("# Hi"));
        let stripped = FileResponse::from_record(&record, false);
        assert!(stripped.data.is_none());
        assert_eq!(stripped.meta.as_ref().unwrap().get("content"), None);
    }
}
