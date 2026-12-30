//! HTTP request/response DTOs for the workspace-changes surface.
#![allow(missing_docs, clippy::module_name_repetitions)]

use serde::{Deserialize, Serialize};

/// One changed file in the workspace's main root.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceChangeFile {
    /// Workspace-relative POSIX path (new side for a rename/copy).
    pub path: String,
    /// `added` | `modified` | `deleted` | `renamed` | `copied` | `untracked` | `conflicted`.
    pub status: String,
    /// True when the change is at least partly staged (index side non-empty).
    pub staged: bool,
    /// Added lines vs HEAD (omitted for untracked/binary files).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub additions: Option<u64>,
    /// Deleted lines vs HEAD (omitted for untracked/binary files).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deletions: Option<u64>,
    /// True when git reports the file as binary.
    pub binary: bool,
}

/// `GET /changes` response.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceChanges {
    /// False when the main root is not inside a git repository.
    pub git: bool,
    /// Absolute path of the main root.
    pub root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    pub files: Vec<WorkspaceChangeFile>,
    /// True when the file count or output byte cap was reached.
    pub truncated: bool,
}

/// `GET /changes/diff` response.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceChangeDiff {
    pub path: String,
    /// Unified diff text (empty for binary or unchanged files).
    pub diff: String,
    pub binary: bool,
    pub truncated: bool,
}

/// `GET /changes` query string.
#[derive(Debug, Clone, Deserialize)]
pub struct ChangesQuery {
    pub base: Option<String>,
    #[serde(rename = "includeUntracked")]
    pub include_untracked: Option<bool>,
}

/// `GET /changes/diff` query string.
#[derive(Debug, Clone, Deserialize)]
pub struct DiffQuery {
    pub path: Option<String>,
    pub staged: Option<bool>,
    pub base: Option<String>,
}
