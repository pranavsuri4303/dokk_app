//! sqlx row type for the files table.
#![allow(missing_docs)]
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::store::{ContentStatus, FileRecord};

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct FileRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub hash: Option<String>,
    pub filename: String,
    pub path: Option<String>,
    pub content_status: String,
    pub meta: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl FileRow {
    pub(crate) fn into_record(self) -> FileRecord {
        // The CHECK constraint keeps content_status inside the enum; an unknown
        // value can only come from manual edits, so fall back to pending.
        let content_status =
            ContentStatus::from_db(&self.content_status).unwrap_or(ContentStatus::Pending);
        FileRecord {
            id: self.id,
            user_id: self.user_id,
            hash: self.hash,
            filename: self.filename,
            path: self.path,
            content_status,
            meta: self.meta,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}
