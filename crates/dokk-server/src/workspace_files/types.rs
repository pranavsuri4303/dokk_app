//! HTTP request/response DTOs for the workspace-files surface.
#![allow(missing_docs, clippy::module_name_repetitions)]

use serde::{Deserialize, Serialize};

/// One directory entry in a listing (never follows symlinks).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFileEntry {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub hidden: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
}

/// One-level directory listing.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFilesListing {
    pub path: String,
    pub entries: Vec<WorkspaceFileEntry>,
    pub truncated: bool,
    pub incomplete: bool,
}

/// File/directory metadata read model.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFileStat {
    pub path: String,
    pub absolute_path: String,
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    pub version: String,
}

/// One paged text window plus the file's stat facts.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFileText {
    pub path: String,
    pub absolute_path: String,
    pub kind: String,
    pub bytes: u64,
    pub version: String,
    pub offset: usize,
    pub lines: usize,
    pub text: String,
    pub eof: bool,
}

/// One bounded name/path search match.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFileSearchMatch {
    pub path: String,
    pub name: String,
    pub kind: String,
}

/// Bounded name/path search result.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFilesSearchResult {
    pub matches: Vec<WorkspaceFileSearchMatch>,
    pub truncated: bool,
    pub incomplete: bool,
}

/// `POST /files/search` request body.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFilesSearchRequest {
    pub query: String,
    #[serde(default)]
    pub excluded_paths: Vec<String>,
    #[serde(default)]
    pub include_hidden: bool,
    #[serde(default)]
    pub respect_gitignore: bool,
}

/// `GET /files` query string.
#[derive(Debug, Clone, Deserialize)]
pub struct ListFilesQuery {
    pub path: Option<String>,
    pub hidden: Option<bool>,
    #[serde(rename = "respectIgnore")]
    pub respect_ignore: Option<bool>,
}

/// `GET /file/stat` query string.
#[derive(Debug, Clone, Deserialize)]
pub struct StatQuery {
    pub path: Option<String>,
}

/// `GET /file/text` query string (1-based line offset, line limit).
#[derive(Debug, Clone, Deserialize)]
pub struct TextQuery {
    pub path: Option<String>,
    pub offset: Option<i64>,
    pub limit: Option<i64>,
}

/// `GET /file/raw` query string (0-based byte offset, byte length).
#[derive(Debug, Clone, Deserialize)]
pub struct RawQuery {
    pub path: Option<String>,
    pub offset: Option<i64>,
    pub length: Option<i64>,
}
