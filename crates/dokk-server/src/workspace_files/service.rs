//! Read-only filesystem browser over a workspace's ordered roots.
#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::module_name_repetitions
)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use tokio::io::{AsyncReadExt, AsyncSeekExt, SeekFrom};
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{WorkspaceRecord, WorkspaceResourceRecord, WorkspaceStore};

use super::confine::{resolve_dir, resolve_file};
use super::errors::{bad_request, not_regular_file, not_text, too_large, workspace_not_found};
use super::search::is_ignored_dir;
use super::types::{
    WorkspaceFileEntry, WorkspaceFileStat, WorkspaceFileText, WorkspaceFilesListing,
    WorkspaceFilesSearchRequest, WorkspaceFilesSearchResult,
};

pub(crate) const LIST_CAP: usize = 2000;
pub(crate) const TEXT_LINE_LIMIT_MAX: i64 = 5000;
pub(crate) const TEXT_PAGE_BYTES_CAP: usize = 2 * 1024 * 1024;
pub(crate) const RAW_FILE_MAX: u64 = 32 * 1024 * 1024;
pub(crate) const RAW_WINDOW_MAX: u64 = 2 * 1024 * 1024;

/// One paged text window.
struct TextPage {
    lines: usize,
    text: String,
    eof: bool,
}

pub struct WorkspaceFileService {
    store: Arc<dyn WorkspaceStore>,
}

impl WorkspaceFileService {
    #[must_use]
    pub fn new(store: Arc<dyn WorkspaceStore>) -> Self {
        Self { store }
    }

    pub async fn list(
        &self,
        id: Uuid,
        user_id: Uuid,
        path: Option<String>,
        hidden: bool,
        respect_ignore: bool,
    ) -> Result<WorkspaceFilesListing, ServerError> {
        let (_, resources) = self.workspace(id, user_id).await?;
        let roots = self.roots(&resources).await;
        let main = roots.first().cloned().ok_or_else(workspace_not_found)?;
        let dir = resolve_dir(&roots, &main, path.as_deref()).await?;

        let mut read = tokio::fs::read_dir(&dir.canonical)
            .await
            .map_err(|_| super::errors::not_found("path not found"))?;
        let mut entries = Vec::new();
        let mut truncated = false;
        while let Ok(Some(entry)) = read.next_entry().await {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_hidden = name.starts_with('.');
            if is_hidden && !hidden {
                continue;
            }
            let Ok(file_type) = entry.file_type().await else {
                continue;
            };
            if file_type.is_dir() && is_ignored_dir(&name) {
                continue;
            }
            if entries.len() >= LIST_CAP {
                truncated = true;
                break;
            }
            let size = if file_type.is_file() {
                entry.metadata().await.map(|metadata| metadata.len()).ok()
            } else {
                None
            };
            entries.push(WorkspaceFileEntry {
                name: name.clone(),
                path: join_rel(&dir.relative, &name),
                kind: if file_type.is_dir() {
                    "directory"
                } else {
                    "file"
                }
                .to_string(),
                hidden: is_hidden,
                size,
            });
        }
        entries.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(WorkspaceFilesListing {
            path: dir.relative,
            entries,
            truncated,
            incomplete: respect_ignore,
        })
    }

    pub async fn stat(
        &self,
        id: Uuid,
        user_id: Uuid,
        path: Option<String>,
    ) -> Result<WorkspaceFileStat, ServerError> {
        let raw = required_path(path.as_deref())?;
        let (_, resources) = self.workspace(id, user_id).await?;
        let roots = self.roots(&resources).await;
        let main = roots.first().cloned().ok_or_else(workspace_not_found)?;
        let file = resolve_file(&roots, &main, Some(raw)).await?;
        let is_dir = file.metadata.is_dir();
        let bytes = file.metadata.is_file().then_some(file.metadata.len());
        Ok(WorkspaceFileStat {
            path: file.relative,
            absolute_path: file.absolute.to_string_lossy().into_owned(),
            kind: if is_dir { "directory" } else { "file" }.to_string(),
            version: version(&file.metadata, bytes.unwrap_or(0)),
            bytes,
        })
    }

    pub async fn text(
        &self,
        id: Uuid,
        user_id: Uuid,
        path: Option<String>,
        offset: Option<i64>,
        limit: Option<i64>,
    ) -> Result<WorkspaceFileText, ServerError> {
        let raw = required_path(path.as_deref())?;
        let offset = parse_offset(offset)?;
        let limit = parse_limit(limit)?;
        let (_, resources) = self.workspace(id, user_id).await?;
        let roots = self.roots(&resources).await;
        let main = roots.first().cloned().ok_or_else(workspace_not_found)?;
        let file = resolve_file(&roots, &main, Some(raw)).await?;
        if !file.metadata.is_file() {
            return Err(not_regular_file());
        }
        let bytes = file.metadata.len();
        if bytes > RAW_FILE_MAX {
            return Err(too_large());
        }
        let content = tokio::fs::read(&file.absolute)
            .await
            .map_err(|_| super::errors::not_found("path not found"))?;
        if content.contains(&0) {
            return Err(not_text());
        }
        let text = std::str::from_utf8(&content).map_err(|_| not_text())?;
        let page = paginate(text, offset, limit);
        Ok(WorkspaceFileText {
            path: file.relative,
            absolute_path: file.absolute.to_string_lossy().into_owned(),
            kind: "file".to_string(),
            bytes,
            version: version(&file.metadata, bytes),
            offset,
            lines: page.lines,
            text: page.text,
            eof: page.eof,
        })
    }

    pub async fn raw(
        &self,
        id: Uuid,
        user_id: Uuid,
        path: Option<String>,
        offset: Option<i64>,
        length: Option<i64>,
    ) -> Result<Vec<u8>, ServerError> {
        let raw = required_path(path.as_deref())?;
        let offset = parse_raw_offset(offset)?;
        let length = parse_raw_length(length)?;
        let (_, resources) = self.workspace(id, user_id).await?;
        let roots = self.roots(&resources).await;
        let main = roots.first().cloned().ok_or_else(workspace_not_found)?;
        let file = resolve_file(&roots, &main, Some(raw)).await?;
        if !file.metadata.is_file() {
            return Err(not_regular_file());
        }
        let size = file.metadata.len();
        if size > RAW_FILE_MAX {
            return Err(too_large());
        }
        if offset >= size || length == 0 {
            return Ok(Vec::new());
        }
        let want = usize::try_from(length.min(size - offset))
            .map_err(|_| bad_request("length out of range"))?;
        let mut handle = tokio::fs::File::open(&file.absolute)
            .await
            .map_err(|_| super::errors::not_found("path not found"))?;
        handle
            .seek(SeekFrom::Start(offset))
            .await
            .map_err(|_| super::errors::not_found("path not found"))?;
        let mut buffer = vec![0_u8; want];
        handle
            .read_exact(&mut buffer)
            .await
            .map_err(|_| super::errors::not_found("path not found"))?;
        Ok(buffer)
    }

    pub async fn search(
        &self,
        id: Uuid,
        user_id: Uuid,
        request: WorkspaceFilesSearchRequest,
    ) -> Result<WorkspaceFilesSearchResult, ServerError> {
        let query = request.query.trim();
        if query.is_empty() {
            return Err(bad_request("query must not be blank"));
        }
        let (_, resources) = self.workspace(id, user_id).await?;
        let roots = self.roots(&resources).await;
        let result = super::search::search(
            &roots,
            query.to_lowercase(),
            request.excluded_paths,
            request.include_hidden,
        )
        .await;
        Ok(WorkspaceFilesSearchResult {
            matches: result.matches,
            truncated: result.truncated,
            incomplete: request.respect_gitignore,
        })
    }

    async fn workspace(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<(WorkspaceRecord, Vec<WorkspaceResourceRecord>), ServerError> {
        self.store
            .get(id, user_id)
            .await?
            .ok_or_else(workspace_not_found)
    }

    async fn roots(&self, resources: &[WorkspaceResourceRecord]) -> Vec<PathBuf> {
        let mut sorted = resources.to_vec();
        sorted.sort_by_key(|resource| resource.position);
        let mut out = Vec::new();
        for resource in &sorted {
            if let Ok(canonical) = tokio::fs::canonicalize(&resource.path).await {
                if !out.contains(&canonical) {
                    out.push(canonical);
                }
            }
        }
        out
    }
}

fn required_path(path: Option<&str>) -> Result<&str, ServerError> {
    path.filter(|value| !value.is_empty())
        .ok_or_else(|| bad_request("path is required"))
}

fn parse_offset(offset: Option<i64>) -> Result<usize, ServerError> {
    let value = offset.unwrap_or(1);
    if value < 1 {
        return Err(bad_request("offset must be at least 1"));
    }
    usize::try_from(value).map_err(|_| bad_request("offset out of range"))
}

fn parse_limit(limit: Option<i64>) -> Result<usize, ServerError> {
    let value = limit.unwrap_or(TEXT_LINE_LIMIT_MAX);
    if value < 1 {
        return Err(bad_request("limit must be at least 1"));
    }
    usize::try_from(value.min(TEXT_LINE_LIMIT_MAX)).map_err(|_| bad_request("limit out of range"))
}

fn parse_raw_offset(offset: Option<i64>) -> Result<u64, ServerError> {
    let value = offset.unwrap_or(0);
    u64::try_from(value).map_err(|_| bad_request("offset must be non-negative"))
}

fn parse_raw_length(length: Option<i64>) -> Result<u64, ServerError> {
    let value = length.unwrap_or_else(|| i64::try_from(RAW_WINDOW_MAX).unwrap_or(i64::MAX));
    let capped = value.min(i64::try_from(RAW_WINDOW_MAX).unwrap_or(i64::MAX));
    u64::try_from(capped).map_err(|_| bad_request("length out of range"))
}

fn version(metadata: &std::fs::Metadata, bytes: u64) -> String {
    let millis = metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map_or(0_u128, |duration| duration.as_millis());
    format!("{millis}-{bytes}")
}

fn paginate(content: &str, offset: usize, limit: usize) -> TextPage {
    let start = offset - 1;
    let all_lines: Vec<&str> = content.split('\n').collect();
    let total = all_lines.len();
    if start >= total {
        return TextPage {
            lines: 0,
            text: String::new(),
            eof: true,
        };
    }
    let mut selected: Vec<&str> = Vec::new();
    let mut accumulated = 0_usize;
    let mut reached_end = false;
    for (index, line) in all_lines.iter().enumerate().skip(start).take(limit) {
        let cost = line.len() + 1;
        if !selected.is_empty() && accumulated + cost > TEXT_PAGE_BYTES_CAP {
            break;
        }
        selected.push(line);
        accumulated += cost;
        if index + 1 == total {
            reached_end = true;
        }
    }
    let lines = selected.len();
    TextPage {
        lines,
        text: selected.join("\n"),
        eof: reached_end,
    }
}

fn join_rel(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    }
}
