#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::error::ServerError;

/// Content-extraction state stored in `files.content_status` (migration 0001).
///
/// The wire keeps the vendor vocabulary (`File.data.status`): use
/// [`ContentStatus::wire`] at the response edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentStatus {
    Pending,
    Processing,
    Ready,
    Error,
}

impl ContentStatus {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Processing => "processing",
            Self::Ready => "ready",
            Self::Error => "error",
        }
    }

    /// Parse the DB value; `None` for anything outside the CHECK constraint.
    #[must_use]
    pub fn from_db(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "processing" => Some(Self::Processing),
            "ready" => Some(Self::Ready),
            "error" => Some(Self::Error),
            _ => None,
        }
    }

    /// Vendor `File.data.status` spelling: ready→completed, error→failed.
    #[must_use]
    pub fn wire(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Processing => "processing",
            Self::Ready => "completed",
            Self::Error => "failed",
        }
    }

    #[must_use]
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Ready | Self::Error)
    }

    /// pending→processing→ready|error; error→processing retries. Ready is terminal.
    #[must_use]
    pub fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Pending, Self::Processing | Self::Error)
                | (Self::Processing, Self::Ready | Self::Error)
                | (Self::Error, Self::Processing)
        )
    }
}

/// Reject an illegal status transition (adapters call this before writing).
pub fn check_transition(from: ContentStatus, to: ContentStatus) -> Result<(), ServerError> {
    if from.can_transition_to(to) {
        Ok(())
    } else {
        Err(ServerError::Conflict(format!(
            "invalid content_status transition {} -> {}",
            from.as_str(),
            to.as_str()
        )))
    }
}

/// Set (Some) or clear (None) the `error` key on `meta`, preserving other keys.
#[must_use]
pub fn meta_with_error(meta: Option<&Value>, error: Option<&str>) -> Value {
    let mut obj = meta_object(meta);
    match error {
        Some(msg) => {
            obj.insert("error".into(), Value::String(msg.to_string()));
        }
        None => {
            obj.remove("error");
        }
    }
    Value::Object(obj)
}

/// Set `name` on `meta` (vendor rename mirrors filename into meta.name).
#[must_use]
pub fn meta_with_name(meta: Option<&Value>, name: &str) -> Value {
    let mut obj = meta_object(meta);
    obj.insert("name".into(), Value::String(name.to_string()));
    Value::Object(obj)
}

/// Extracted text read by knowledge retrieval (`knowledge::retrieval::file_text`).
#[must_use]
pub fn meta_content(meta: Option<&Value>) -> Option<String> {
    meta.and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
}

/// Set (Some) or clear (None) the `content` key on `meta`, preserving other keys.
#[must_use]
pub fn meta_with_content(meta: Option<&Value>, content: Option<&str>) -> Value {
    let mut obj = meta_object(meta);
    match content {
        Some(text) => {
            obj.insert("content".into(), Value::String(text.to_string()));
        }
        None => {
            obj.remove("content");
        }
    }
    Value::Object(obj)
}

fn meta_object(meta: Option<&Value>) -> Map<String, Value> {
    match meta {
        Some(Value::Object(map)) => map.clone(),
        _ => Map::new(),
    }
}

/// Vendor `_glob_to_like_pattern` (models/files.py:325-345): escape `\`, `%`,
/// `_` as literals, then `*`→`%` and `?`→`_` for SQL ILIKE.
#[must_use]
pub fn glob_to_like_pattern(glob: &str) -> String {
    let mut out = String::with_capacity(glob.len());
    for ch in glob.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '%' => out.push_str("\\%"),
            '_' => out.push_str("\\_"),
            '*' => out.push('%'),
            '?' => out.push('_'),
            other => out.push(other),
        }
    }
    out
}

/// Case-insensitive glob match (`*`, `?`) matching the LIKE conversion above;
/// used by the mock store so its search semantics equal the Postgres ILIKE.
#[must_use]
pub fn glob_matches(pattern: &str, value: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let v: Vec<char> = value.to_lowercase().chars().collect();
    let (mut pi, mut vi) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut mark = 0usize;
    while vi < v.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == v[vi]) {
            pi += 1;
            vi += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = vi;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            vi = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub hash: Option<String>,
    pub filename: String,
    pub path: Option<String>,
    pub content_status: ContentStatus,
    pub meta: Option<Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[async_trait]
pub trait FileStore: Send + Sync {
    async fn get_file(&self, id: Uuid) -> Result<Option<FileRecord>, ServerError>;
    async fn find_file_by_hash(
        &self,
        user_id: Uuid,
        hash: &str,
    ) -> Result<Option<FileRecord>, ServerError>;
    /// `user_id` None = every user's files (admin bypass).
    async fn list_files(
        &self,
        user_id: Option<Uuid>,
        skip: i64,
        limit: i64,
    ) -> Result<Vec<FileRecord>, ServerError>;
    async fn count_files(&self, user_id: Option<Uuid>) -> Result<i64, ServerError>;
    /// Glob match on filename, case-insensitive; `user_id` None = all users.
    async fn search_files(
        &self,
        user_id: Option<Uuid>,
        pattern: &str,
        skip: i64,
        limit: i64,
    ) -> Result<Vec<FileRecord>, ServerError>;
    async fn create_file(&self, record: FileRecord) -> Result<FileRecord, ServerError>;
    /// Persist the row together with its raw uploaded bytes (`files.blob`).
    async fn create_file_with_blob(
        &self,
        record: FileRecord,
        blob: &[u8],
    ) -> Result<FileRecord, ServerError>;
    /// Raw bytes of a stored blob; `None` when the row or blob is absent.
    async fn get_file_blob(&self, id: Uuid) -> Result<Option<Vec<u8>>, ServerError>;
    /// Set (Some) or clear (None) extracted text in `meta.content`.
    async fn set_file_content(
        &self,
        id: Uuid,
        content: Option<&str>,
    ) -> Result<Option<FileRecord>, ServerError>;
    async fn rename_file(
        &self,
        id: Uuid,
        filename: &str,
    ) -> Result<Option<FileRecord>, ServerError>;
    /// Enforces [`ContentStatus::can_transition_to`]; `error` lands in
    /// `meta.error` and is cleared by a non-error transition.
    async fn update_content_status(
        &self,
        id: Uuid,
        status: ContentStatus,
        error: Option<&str>,
    ) -> Result<Option<FileRecord>, ServerError>;
    async fn delete_file(&self, id: Uuid) -> Result<bool, ServerError>;
    async fn delete_all_files(&self) -> Result<bool, ServerError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_transitions_cover_the_machine() {
        use ContentStatus::{Error, Pending, Processing, Ready};
        assert!(Pending.can_transition_to(Processing));
        assert!(Pending.can_transition_to(Error));
        assert!(Processing.can_transition_to(Ready));
        assert!(Processing.can_transition_to(Error));
        assert!(Error.can_transition_to(Processing));
        assert!(!Ready.can_transition_to(Processing));
        assert!(!Pending.can_transition_to(Ready));
        assert!(!Processing.can_transition_to(Pending));
        assert!(check_transition(Processing, Ready).is_ok());
        assert!(matches!(
            check_transition(Ready, Processing),
            Err(ServerError::Conflict(_))
        ));
    }

    #[test]
    fn wire_spelling_maps_dokk_statuses() {
        assert_eq!(ContentStatus::Pending.wire(), "pending");
        assert_eq!(ContentStatus::Processing.wire(), "processing");
        assert_eq!(ContentStatus::Ready.wire(), "completed");
        assert_eq!(ContentStatus::Error.wire(), "failed");
        assert_eq!(ContentStatus::from_db("ready"), Some(ContentStatus::Ready));
        assert_eq!(ContentStatus::from_db("bogus"), None);
    }

    #[test]
    fn meta_helpers_merge_and_clear_keys() {
        let base = serde_json::json!({"name": "a.txt", "size": 3});
        let with_err = meta_with_error(Some(&base), Some("boom"));
        assert_eq!(with_err["error"], "boom");
        assert_eq!(with_err["name"], "a.txt");
        let cleared = meta_with_error(Some(&with_err), None);
        assert!(cleared.get("error").is_none());
        let named = meta_with_name(Some(&base), "b.txt");
        assert_eq!(named["name"], "b.txt");
    }

    #[test]
    fn meta_content_roundtrip_and_blank_filter() {
        let base = serde_json::json!({"name": "a.txt"});
        let with = meta_with_content(Some(&base), Some("hello"));
        assert_eq!(with["content"], "hello");
        assert_eq!(with["name"], "a.txt");
        assert_eq!(meta_content(Some(&with)).as_deref(), Some("hello"));
        let cleared = meta_with_content(Some(&with), None);
        assert!(cleared.get("content").is_none());
        assert!(meta_content(Some(&cleared)).is_none());
        assert!(meta_content(Some(&serde_json::json!({"content": "  "}))).is_none());
        assert!(meta_content(None).is_none());
    }

    #[test]
    fn glob_to_like_escapes_and_translates() {
        assert_eq!(glob_to_like_pattern("*.txt"), "%.txt");
        assert_eq!(glob_to_like_pattern("file?.doc"), "file_.doc");
        assert_eq!(glob_to_like_pattern("100%_a\\b"), "100\\%\\_a\\\\b");
        assert_eq!(glob_to_like_pattern("*"), "%");
    }

    #[test]
    fn glob_matches_mirrors_like_semantics() {
        assert!(glob_matches("*.txt", "notes.TXT"));
        assert!(glob_matches("file?.doc", "file1.doc"));
        assert!(!glob_matches("file?.doc", "file10.doc"));
        assert!(glob_matches("*", "anything"));
        assert!(glob_matches("100%_*", "100%_done"));
        assert!(!glob_matches("100%", "100x"));
        assert!(glob_matches("a\\b*", "a\\bcd"));
    }
}
