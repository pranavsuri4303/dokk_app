//! `workspace-files` domain — read-only workspace filesystem browser
//! (`docs/api/domains/workspace-files.json`). Contract-only fields: the owned
//! server confines every path to a workspace's ordered roots and enforces the
//! read-only caps (2000-entry listing, 2 MiB text page / 32 MiB raw ceiling).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::resources::send_json;
use crate::transport::{encode_path_segment, validate_uuid, Transport, TransportRequest};

/// One directory entry. Symlinks are reported as `file` with no `size`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct WorkspaceFileEntry {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub hidden: bool,
    #[serde(default)]
    pub size: Option<i64>,
}

/// One-level directory listing, entries sorted by name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct WorkspaceFilesListing {
    pub path: String,
    pub entries: Vec<WorkspaceFileEntry>,
    pub truncated: bool,
    pub incomplete: bool,
}

/// File or directory metadata read model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct WorkspaceFileStat {
    pub path: String,
    #[serde(rename = "absolutePath")]
    pub absolute_path: String,
    pub kind: String,
    #[serde(default)]
    pub bytes: Option<i64>,
    pub version: String,
}

/// One paged text window plus the file's stat facts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct WorkspaceFileText {
    pub path: String,
    #[serde(rename = "absolutePath")]
    pub absolute_path: String,
    pub kind: String,
    pub bytes: i64,
    pub version: String,
    pub offset: i64,
    pub lines: i64,
    pub text: String,
    pub eof: bool,
}

/// One search match.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct WorkspaceFileSearchMatch {
    pub path: String,
    pub name: String,
    pub kind: String,
}

/// Bounded search result, matches sorted by path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct WorkspaceFilesSearchResult {
    pub matches: Vec<WorkspaceFileSearchMatch>,
    pub truncated: bool,
    pub incomplete: bool,
}

/// Bounded name/path search request body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct WorkspaceFilesSearchRequest {
    pub query: String,
    #[serde(
        default,
        rename = "excludedPaths",
        skip_serializing_if = "Option::is_none"
    )]
    pub excluded_paths: Option<Vec<String>>,
    #[serde(
        default,
        rename = "includeHidden",
        skip_serializing_if = "Option::is_none"
    )]
    pub include_hidden: Option<bool>,
    #[serde(
        default,
        rename = "respectGitignore",
        skip_serializing_if = "Option::is_none"
    )]
    pub respect_gitignore: Option<bool>,
}

/// `workspace-files` domain client, bound to a transport + credential by
/// [`crate::DokkClient::workspace_files`].
#[derive(Clone)]
pub struct WorkspaceFilesResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl WorkspaceFilesResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// List one directory (`GET /api/v1/workspaces/{id}/files`).
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`] /
    /// [`DokkClientError::InvalidInput`] (bad UUID).
    pub async fn list(
        &self,
        workspace_id: &str,
        path: Option<&str>,
        hidden: Option<bool>,
        respect_ignore: Option<bool>,
    ) -> Result<WorkspaceFilesListing, DokkClientError> {
        validate_uuid(workspace_id)?;
        let url = format!(
            "/api/v1/workspaces/{}/files",
            encode_path_segment(workspace_id)
        );
        let mut req = TransportRequest::get(url, self.auth.clone());
        if let Some(p) = path {
            req = req.with_query("path", p);
        }
        if let Some(h) = hidden {
            req = req.with_query("hidden", h.to_string());
        }
        if let Some(r) = respect_ignore {
            req = req.with_query("respectIgnore", r.to_string());
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Stat one entry (`GET /api/v1/workspaces/{id}/file/stat`).
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`] /
    /// [`DokkClientError::InvalidInput`] (bad UUID).
    pub async fn stat(
        &self,
        workspace_id: &str,
        path: &str,
    ) -> Result<WorkspaceFileStat, DokkClientError> {
        validate_uuid(workspace_id)?;
        let url = format!(
            "/api/v1/workspaces/{}/file/stat",
            encode_path_segment(workspace_id)
        );
        let req = TransportRequest::get(url, self.auth.clone()).with_query("path", path);
        send_json(self.transport.as_ref(), req).await
    }

    /// Read one page of UTF-8 text (`GET /api/v1/workspaces/{id}/file/text`).
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`] /
    /// [`DokkClientError::InvalidInput`] (bad UUID).
    pub async fn read_text(
        &self,
        workspace_id: &str,
        path: &str,
        offset: Option<u64>,
        limit: Option<u64>,
    ) -> Result<WorkspaceFileText, DokkClientError> {
        validate_uuid(workspace_id)?;
        let url = format!(
            "/api/v1/workspaces/{}/file/text",
            encode_path_segment(workspace_id)
        );
        let mut req = TransportRequest::get(url, self.auth.clone()).with_query("path", path);
        if let Some(o) = offset {
            req = req.with_query("offset", o.to_string());
        }
        if let Some(l) = limit {
            req = req.with_query("limit", l.to_string());
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Read a raw byte window (`GET /api/v1/workspaces/{id}/file/raw`).
    /// The response is `application/octet-stream`; body bytes are returned
    /// unparsed.
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] /
    /// [`DokkClientError::InvalidInput`] (bad UUID).
    pub async fn read_raw(
        &self,
        workspace_id: &str,
        path: &str,
        offset: Option<u64>,
        length: Option<u64>,
    ) -> Result<Vec<u8>, DokkClientError> {
        validate_uuid(workspace_id)?;
        let url = format!(
            "/api/v1/workspaces/{}/file/raw",
            encode_path_segment(workspace_id)
        );
        let mut req = TransportRequest::get(url, self.auth.clone()).with_query("path", path);
        if let Some(o) = offset {
            req = req.with_query("offset", o.to_string());
        }
        if let Some(l) = length {
            req = req.with_query("length", l.to_string());
        }
        let resp = self.transport.request(req).await?;
        Ok(resp.body)
    }

    /// Bounded name/path search (`POST /api/v1/workspaces/{id}/files/search`).
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`] /
    /// [`DokkClientError::InvalidInput`] (bad UUID).
    pub async fn search(
        &self,
        workspace_id: &str,
        query: &str,
        excluded_paths: &[String],
        include_hidden: Option<bool>,
        respect_gitignore: Option<bool>,
    ) -> Result<WorkspaceFilesSearchResult, DokkClientError> {
        validate_uuid(workspace_id)?;
        let url = format!(
            "/api/v1/workspaces/{}/files/search",
            encode_path_segment(workspace_id)
        );
        let request = WorkspaceFilesSearchRequest {
            query: query.to_string(),
            excluded_paths: (!excluded_paths.is_empty()).then(|| excluded_paths.to_vec()),
            include_hidden,
            respect_gitignore,
        };
        let body = serde_json::to_value(request).map_err(DokkClientError::from)?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(url, self.auth.clone(), body),
        )
        .await
    }
}

#[cfg(test)]
#[path = "workspace-files/tests.rs"]
mod tests;
