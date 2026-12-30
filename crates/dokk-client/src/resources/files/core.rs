//! `FilesResource` — REST client for the `files` domain.

use std::sync::Arc;

use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::resources::send_json;
use crate::transport::{
    encode_path_segment, validate_uuid, HttpMethod, MultipartPart, Transport, TransportBody,
    TransportRequest,
};

use super::types::{
    FileContentResponse, FileDetailResponse, FileListResponse, FileMessageResponse, FileModel,
    FileProcessStatus, FileUploadResponse,
};

/// `files` domain client, bound to a transport + credential by [`crate::DokkClient::files`].
#[derive(Clone)]
pub struct FilesResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl FilesResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// List files, 50 per page, newest-updated first (`GET /api/v1/files/`).
    /// `page` is 1-indexed (default 1). `content=false` omits `data` on each item.
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn list(
        &self,
        page: Option<u32>,
        content: Option<bool>,
    ) -> Result<FileListResponse, DokkClientError> {
        let mut req = TransportRequest::get("/api/v1/files/", self.auth.clone());
        if let Some(p) = page {
            req = req.with_query("page", p.to_string());
        }
        if let Some(c) = content {
            req = req.with_query("content", c.to_string());
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Upload a file via `multipart/form-data` (`POST /api/v1/files/`).
    /// `metadata` is an optional JSON-encoded string (honoured keys: `knowledge_id`,
    /// `file_hash`, `directory_id`, `channel_id`; `routers/files.py:449-499`).
    /// `process` defaults to `true` on the server.
    /// # Errors
    /// [`DokkClientError::Http`] (400 bad extension/metadata, 413 too large) / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn upload(
        &self,
        filename: &str,
        content_type: &str,
        bytes: Vec<u8>,
        metadata: Option<&str>,
        process: Option<bool>,
    ) -> Result<FileUploadResponse, DokkClientError> {
        let mut parts = vec![MultipartPart {
            name: "file".to_string(),
            filename: Some(filename.to_string()),
            content_type: Some(content_type.to_string()),
            bytes,
        }];
        if let Some(meta_str) = metadata {
            parts.push(MultipartPart {
                name: "metadata".to_string(),
                filename: None,
                content_type: None,
                bytes: meta_str.as_bytes().to_vec(),
            });
        }
        let mut req = TransportRequest::new(HttpMethod::Post, "/api/v1/files/", self.auth.clone())
            .with_body(TransportBody::Multipart { parts });
        if let Some(p) = process {
            req = req.with_query("process", p.to_string());
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Search files by glob filename pattern (`GET /api/v1/files/search`).
    /// Returns 404 when nothing matches — vendor `routers/files.py:675-679`.
    /// # Errors
    /// [`DokkClientError::Http`] (404 no matches) / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn search(
        &self,
        filename: &str,
        content: Option<bool>,
        skip: Option<i64>,
        limit: Option<i64>,
    ) -> Result<Vec<FileModel>, DokkClientError> {
        let mut req = TransportRequest::get("/api/v1/files/search", self.auth.clone())
            .with_query("filename", filename);
        if let Some(c) = content {
            req = req.with_query("content", c.to_string());
        }
        if let Some(s) = skip {
            req = req.with_query("skip", s.to_string());
        }
        if let Some(l) = limit {
            req = req.with_query("limit", l.to_string());
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Search the caller's own files by glob pattern (`GET /api/v1/files/user/search`).
    /// An empty array is not an error (unlike `search`).
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn search_user(
        &self,
        filename: Option<&str>,
        content: Option<bool>,
        skip: Option<i64>,
        limit: Option<i64>,
    ) -> Result<Vec<FileModel>, DokkClientError> {
        let mut req = TransportRequest::get("/api/v1/files/user/search", self.auth.clone());
        if let Some(f) = filename {
            req = req.with_query("filename", f);
        }
        if let Some(c) = content {
            req = req.with_query("content", c.to_string());
        }
        if let Some(s) = skip {
            req = req.with_query("skip", s.to_string());
        }
        if let Some(l) = limit {
            req = req.with_query("limit", l.to_string());
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Count files (`GET /api/v1/files/count`).
    /// Admins see the total across all users; non-admins see only their own.
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn count(&self) -> Result<i64, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/files/count", self.auth.clone()),
        )
        .await
    }

    /// Count the caller's own files (`GET /api/v1/files/user/count`).
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn count_user(&self) -> Result<i64, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/files/user/count", self.auth.clone()),
        )
        .await
    }

    /// Delete every file (admin only) (`DELETE /api/v1/files/all`).
    /// # Errors
    /// [`DokkClientError::Http`] (403 not admin) / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn delete_all(&self) -> Result<FileMessageResponse, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(HttpMethod::Delete, "/api/v1/files/all", self.auth.clone()),
        )
        .await
    }

    /// Get one file with `full_text` flag (`GET /api/v1/files/{id}`).
    /// # Errors
    /// [`DokkClientError::Http`] (404 not found/accessible) / [`DokkClientError::Network`] / [`DokkClientError::Decode`] / [`DokkClientError::InvalidInput`] (bad UUID).
    pub async fn get(&self, id: &str) -> Result<FileDetailResponse, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/files/{}", encode_path_segment(id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Delete one file (`DELETE /api/v1/files/{id}`).
    /// # Errors
    /// [`DokkClientError::Http`] (404 not found/no write access) / [`DokkClientError::Network`] / [`DokkClientError::Decode`] / [`DokkClientError::InvalidInput`] (bad UUID).
    pub async fn delete(&self, id: &str) -> Result<FileMessageResponse, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/files/{}", encode_path_segment(id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(HttpMethod::Delete, path, self.auth.clone()),
        )
        .await
    }

    /// Poll extraction status (`GET /api/v1/files/{id}/process/status`).
    /// JSON poll only (`stream=false`). The SSE stream variant is skipped: it
    /// requires a streaming status type outside the completions module.
    /// # Errors
    /// [`DokkClientError::Http`] (404) / [`DokkClientError::Network`] / [`DokkClientError::Decode`] / [`DokkClientError::InvalidInput`] (bad UUID).
    pub async fn process_status(&self, id: &str) -> Result<FileProcessStatus, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/files/{}/process/status", encode_path_segment(id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Get extracted text content (`GET /api/v1/files/{id}/data/content`).
    /// # Errors
    /// [`DokkClientError::Http`] (404) / [`DokkClientError::Network`] / [`DokkClientError::Decode`] / [`DokkClientError::InvalidInput`] (bad UUID).
    pub async fn data_content(&self, id: &str) -> Result<FileContentResponse, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/files/{}/data/content", encode_path_segment(id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Replace extracted text and re-index (`POST /api/v1/files/{id}/data/content/update`).
    /// # Errors
    /// [`DokkClientError::Http`] (400 empty, 404 no access, 413 too large) / [`DokkClientError::Network`] / [`DokkClientError::Decode`] / [`DokkClientError::InvalidInput`] (bad UUID).
    pub async fn update_data_content(
        &self,
        id: &str,
        content: &str,
    ) -> Result<FileContentResponse, DokkClientError> {
        validate_uuid(id)?;
        let path = format!(
            "/api/v1/files/{}/data/content/update",
            encode_path_segment(id)
        );
        let body = serde_json::json!({ "content": content });
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    /// Rename a file (`POST /api/v1/files/{id}/rename`).
    /// # Errors
    /// [`DokkClientError::Http`] (400 empty filename, 404 no access) / [`DokkClientError::Network`] / [`DokkClientError::Decode`] / [`DokkClientError::InvalidInput`] (bad UUID).
    pub async fn rename(&self, id: &str, filename: &str) -> Result<FileModel, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/files/{}/rename", encode_path_segment(id));
        let body = serde_json::json!({ "filename": filename });
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }
}
