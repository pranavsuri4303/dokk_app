//! `workspace-files` domain FFI surface — the read-only workspace filesystem
//! browser (`docs/api/domains/workspace-files.json`). Maps `dokk-client` wire
//! types to flat `DokkWorkspace*` records; wire types never cross `UniFFI`.

use dokk_client::resources::{
    WorkspaceFileEntry, WorkspaceFileSearchMatch, WorkspaceFileStat, WorkspaceFileText,
    WorkspaceFilesListing, WorkspaceFilesSearchResult,
};

use super::{DokkController, DokkError};

/// One directory entry. Symlinks are reported as `file` with no `size`.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkWorkspaceFileEntry {
    /// Base name.
    pub name: String,
    /// Workspace-relative POSIX path.
    pub path: String,
    /// `"file"` | `"directory"`.
    pub kind: String,
    /// True when the name is dot-prefixed.
    pub hidden: bool,
    /// Byte length, present only for regular files.
    pub size: Option<i64>,
}

/// One-level directory listing, entries sorted by name.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkWorkspaceFileListing {
    /// Workspace-relative POSIX path of the listed directory.
    pub path: String,
    /// Direct children.
    pub entries: Vec<DokkWorkspaceFileEntry>,
    /// True when more than 2000 entries qualified.
    pub truncated: bool,
    /// True when `respectIgnore` was requested but not honored.
    pub incomplete: bool,
}

/// File or directory metadata read model.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkWorkspaceFileStat {
    /// Workspace-relative POSIX path.
    pub path: String,
    /// Resolved physical absolute path.
    pub absolute_path: String,
    /// `"file"` | `"directory"`.
    pub kind: String,
    /// Byte length, present only for files.
    pub bytes: Option<i64>,
    /// Deterministic `{mtime_millis}-{bytes}` signature.
    pub version: String,
}

/// One paged text window plus the file's stat facts.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkWorkspaceFileText {
    /// Workspace-relative POSIX path.
    pub path: String,
    /// Resolved physical absolute path.
    pub absolute_path: String,
    /// Always `"file"`.
    pub kind: String,
    /// File byte length.
    pub bytes: i64,
    /// Deterministic `{mtime_millis}-{bytes}` signature.
    pub version: String,
    /// 1-based first line of this page.
    pub offset: i64,
    /// Number of lines in this page.
    pub lines: i64,
    /// Page text, lines joined by `\n`, no trailing newline.
    pub text: String,
    /// True only when the file's last line is included.
    pub eof: bool,
}

/// A raw byte window (`application/octet-stream`).
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkWorkspaceFileBytes {
    /// The returned bytes; a window past EOF returns fewer or zero bytes.
    pub bytes: Vec<u8>,
}

/// One search match.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkWorkspaceFileSearchMatch {
    /// Workspace-relative POSIX path.
    pub path: String,
    /// Base name.
    pub name: String,
    /// `"file"` | `"directory"`.
    pub kind: String,
}

/// Bounded search result, matches sorted by path.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkWorkspaceFileSearchResult {
    /// Matches.
    pub matches: Vec<DokkWorkspaceFileSearchMatch>,
    /// True when a walk bound (500 dirs / 5000 files / 200 matches) was hit.
    pub truncated: bool,
    /// True when `respectGitignore` was requested but not honored.
    pub incomplete: bool,
}

#[uniffi::export]
impl DokkController {
    /// `GET /api/v1/workspaces/{id}/files`.
    ///
    /// # Errors
    ///
    /// See [`DokkError`]: `NotConfigured`, `Auth`, `Network`, `Server`, `Decode`.
    pub async fn list_workspace_files(
        &self,
        workspace_id: String,
        path: Option<String>,
        hidden: Option<bool>,
        respect_ignore: Option<bool>,
    ) -> Result<DokkWorkspaceFileListing, DokkError> {
        let listing = self
            .dispatch(move |client| async move {
                client
                    .workspace_files()
                    .list(&workspace_id, path.as_deref(), hidden, respect_ignore)
                    .await
            })
            .await?;
        Ok(listing.into())
    }

    /// `GET /api/v1/workspaces/{id}/file/stat`.
    ///
    /// # Errors
    ///
    /// See [`DokkError`].
    pub async fn stat_workspace_file(
        &self,
        workspace_id: String,
        path: String,
    ) -> Result<DokkWorkspaceFileStat, DokkError> {
        let stat = self
            .dispatch(move |client| async move {
                client.workspace_files().stat(&workspace_id, &path).await
            })
            .await?;
        Ok(stat.into())
    }

    /// `GET /api/v1/workspaces/{id}/file/text`.
    ///
    /// # Errors
    ///
    /// See [`DokkError`].
    pub async fn read_workspace_file_text(
        &self,
        workspace_id: String,
        path: String,
        offset: Option<u64>,
        limit: Option<u64>,
    ) -> Result<DokkWorkspaceFileText, DokkError> {
        let text = self
            .dispatch(move |client| async move {
                client
                    .workspace_files()
                    .read_text(&workspace_id, &path, offset, limit)
                    .await
            })
            .await?;
        Ok(text.into())
    }

    /// `GET /api/v1/workspaces/{id}/file/raw` (raw bytes).
    ///
    /// # Errors
    ///
    /// See [`DokkError`].
    pub async fn read_workspace_file_raw(
        &self,
        workspace_id: String,
        path: String,
        offset: Option<u64>,
        length: Option<u64>,
    ) -> Result<DokkWorkspaceFileBytes, DokkError> {
        let bytes = self
            .dispatch(move |client| async move {
                client
                    .workspace_files()
                    .read_raw(&workspace_id, &path, offset, length)
                    .await
            })
            .await?;
        Ok(DokkWorkspaceFileBytes { bytes })
    }

    /// `POST /api/v1/workspaces/{id}/files/search`.
    ///
    /// # Errors
    ///
    /// See [`DokkError`].
    #[allow(clippy::too_many_arguments)]
    pub async fn search_workspace_files(
        &self,
        workspace_id: String,
        query: String,
        excluded_paths: Vec<String>,
        include_hidden: Option<bool>,
        respect_gitignore: Option<bool>,
    ) -> Result<DokkWorkspaceFileSearchResult, DokkError> {
        let result = self
            .dispatch(move |client| async move {
                client
                    .workspace_files()
                    .search(
                        &workspace_id,
                        &query,
                        &excluded_paths,
                        include_hidden,
                        respect_gitignore,
                    )
                    .await
            })
            .await?;
        Ok(result.into())
    }
}

impl From<WorkspaceFilesListing> for DokkWorkspaceFileListing {
    fn from(value: WorkspaceFilesListing) -> Self {
        Self {
            path: value.path,
            entries: value.entries.into_iter().map(Into::into).collect(),
            truncated: value.truncated,
            incomplete: value.incomplete,
        }
    }
}

impl From<WorkspaceFileEntry> for DokkWorkspaceFileEntry {
    fn from(value: WorkspaceFileEntry) -> Self {
        Self {
            name: value.name,
            path: value.path,
            kind: value.kind,
            hidden: value.hidden,
            size: value.size,
        }
    }
}

impl From<WorkspaceFileStat> for DokkWorkspaceFileStat {
    fn from(value: WorkspaceFileStat) -> Self {
        Self {
            path: value.path,
            absolute_path: value.absolute_path,
            kind: value.kind,
            bytes: value.bytes,
            version: value.version,
        }
    }
}

impl From<WorkspaceFileText> for DokkWorkspaceFileText {
    fn from(value: WorkspaceFileText) -> Self {
        Self {
            path: value.path,
            absolute_path: value.absolute_path,
            kind: value.kind,
            bytes: value.bytes,
            version: value.version,
            offset: value.offset,
            lines: value.lines,
            text: value.text,
            eof: value.eof,
        }
    }
}

impl From<WorkspaceFilesSearchResult> for DokkWorkspaceFileSearchResult {
    fn from(value: WorkspaceFilesSearchResult) -> Self {
        Self {
            matches: value.matches.into_iter().map(Into::into).collect(),
            truncated: value.truncated,
            incomplete: value.incomplete,
        }
    }
}

impl From<WorkspaceFileSearchMatch> for DokkWorkspaceFileSearchMatch {
    fn from(value: WorkspaceFileSearchMatch) -> Self {
        Self {
            path: value.path,
            name: value.name,
            kind: value.kind,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::test_support::api_key_controller;
    use dokk_client::{HttpMethod, MockTransport};
    use serde_json::json;
    use std::sync::Arc;

    const WS_UUID: &str = "aaaaaaaa-1111-4bbb-8ccc-dddddddddddd";

    #[tokio::test]
    async fn list_maps_records() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/workspaces/{WS_UUID}/files"),
            200,
            json!({
                "path": "",
                "entries": [
                    { "name": "README.md", "path": "README.md", "kind": "file", "hidden": false, "size": 12 }
                ],
                "truncated": false,
                "incomplete": false
            }),
        );
        let c = api_key_controller(mock);
        let listing = c
            .list_workspace_files(WS_UUID.into(), None, None, None)
            .await
            .unwrap();
        assert_eq!(listing.path, "");
        assert_eq!(listing.entries.len(), 1);
        assert_eq!(listing.entries[0].size, Some(12));
    }

    #[tokio::test]
    async fn raw_returns_bytes() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(
            HttpMethod::Get,
            &format!("/api/v1/workspaces/{WS_UUID}/file/raw?path=a.bin"),
            200,
            "\u{0}\u{1}\u{2}\u{3}",
        );
        let c = api_key_controller(mock);
        let bytes = c
            .read_workspace_file_raw(WS_UUID.into(), "a.bin".into(), None, None)
            .await
            .unwrap();
        assert_eq!(bytes.bytes, vec![0, 1, 2, 3]);
    }

    #[tokio::test]
    async fn not_found_maps_to_server() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/workspaces/{WS_UUID}/files"),
            404,
            json!({ "error": "not-found: no such workspace" }),
        );
        let c = api_key_controller(mock);
        let err = c
            .list_workspace_files(WS_UUID.into(), None, None, None)
            .await
            .unwrap_err();
        assert_eq!(err, DokkError::Server { status: 404 });
    }

    #[tokio::test]
    async fn outside_workspace_maps_to_auth() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/workspaces/{WS_UUID}/file/stat?path=.."),
            403,
            json!({ "error": "outside-workspace: escape" }),
        );
        let c = api_key_controller(mock);
        let err = c
            .stat_workspace_file(WS_UUID.into(), "..".into())
            .await
            .unwrap_err();
        assert_eq!(err, DokkError::Auth);
    }
}
