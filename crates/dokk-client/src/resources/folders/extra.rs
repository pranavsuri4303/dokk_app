use super::types::{
    FolderChatPriority, FolderChatStatus, FolderChatsEnvelope, FolderReadReceipt, FolderView,
};
use crate::error::DokkClientError;
use crate::resources::send_json;
use crate::transport::{encode_path_segment, validate_uuid, TransportRequest};

impl super::FoldersResource {
    /// Chats inside a folder (`GET /{id}/shared/chats`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    #[allow(clippy::too_many_arguments)]
    pub async fn shared_chats(
        &self,
        folder_id: &str,
        page: Option<u32>,
        sort_by: Option<&str>,
        sort_dir: Option<&str>,
        workspace: Option<bool>,
        search: Option<&str>,
    ) -> Result<FolderChatsEnvelope, DokkClientError> {
        validate_uuid(folder_id)?;
        let path = format!(
            "/api/v1/folders/{}/shared/chats",
            encode_path_segment(folder_id)
        );
        let mut req = TransportRequest::get(path, self.auth.clone());
        if let Some(page) = page {
            req = req.with_query("page", page.to_string());
        }
        if let Some(sort_by) = sort_by {
            req = req.with_query("sort_by", sort_by);
        }
        if let Some(sort_dir) = sort_dir {
            req = req.with_query("sort_dir", sort_dir);
        }
        if let Some(workspace) = workspace {
            if workspace {
                req = req.with_query("workspace", "true");
            }
        }
        if let Some(search) = search {
            req = req.with_query("search", search);
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Mark folder subtree read (`POST /{id}/read`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn mark_read(&self, folder_id: &str) -> Result<FolderReadReceipt, DokkClientError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}/read", encode_path_segment(folder_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), serde_json::json!({})),
        )
        .await
    }

    /// Get folder view state (`GET /{id}/view`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn view(&self, folder_id: &str) -> Result<FolderView, DokkClientError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}/view", encode_path_segment(folder_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Save folder view state (`POST /{id}/view`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] (409 revision conflict, 413 body too large,
    /// 422 unparseable), [`DokkClientError::Network`], [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn save_view(
        &self,
        folder_id: &str,
        state: serde_json::Value,
        revision: i64,
    ) -> Result<FolderView, DokkClientError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}/view", encode_path_segment(folder_id));
        let body = serde_json::json!({ "state": state, "revision": revision });
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    /// Folder automations (`GET /{id}/automations`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn automations(
        &self,
        folder_id: &str,
    ) -> Result<Vec<serde_json::Value>, DokkClientError> {
        validate_uuid(folder_id)?;
        let path = format!(
            "/api/v1/folders/{}/automations",
            encode_path_segment(folder_id)
        );
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Folder notes (`GET /{id}/notes`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn notes(
        &self,
        folder_id: &str,
        page: Option<u32>,
        query: Option<&str>,
    ) -> Result<serde_json::Value, DokkClientError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}/notes", encode_path_segment(folder_id));
        let mut req = TransportRequest::get(path, self.auth.clone());
        if let Some(page) = page {
            req = req.with_query("page", page.to_string());
        }
        if let Some(query) = query {
            req = req.with_query("query", query);
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Folder library (`GET /{id}/library`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn library(
        &self,
        folder_id: &str,
        limit: Option<u32>,
        query: Option<&str>,
    ) -> Result<serde_json::Value, DokkClientError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}/library", encode_path_segment(folder_id));
        let mut req = TransportRequest::get(path, self.auth.clone());
        if let Some(limit) = limit {
            req = req.with_query("limit", limit.to_string());
        }
        if let Some(query) = query {
            req = req.with_query("query", query);
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Chat participants (`GET /{id}/users`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn users(&self, folder_id: &str) -> Result<Vec<serde_json::Value>, DokkClientError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}/users", encode_path_segment(folder_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Folder tags (`GET /{id}/tags`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn tags(&self, folder_id: &str) -> Result<Vec<serde_json::Value>, DokkClientError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}/tags", encode_path_segment(folder_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Set/clear chat board status (`PATCH /{id}/chats/{chat_id}/status`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] (403 not editor and not own chat, 422 invalid
    /// status id), [`DokkClientError::Network`], [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn set_chat_status(
        &self,
        folder_id: &str,
        chat_id: &str,
        status: Option<&str>,
    ) -> Result<FolderChatStatus, DokkClientError> {
        validate_uuid(folder_id)?;
        validate_uuid(chat_id)?;
        let path = format!(
            "/api/v1/folders/{}/chats/{}/status",
            encode_path_segment(folder_id),
            encode_path_segment(chat_id)
        );
        let body = serde_json::json!({ "status": status });
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(crate::transport::HttpMethod::Patch, path, self.auth.clone())
                .with_body(crate::transport::TransportBody::Json(body)),
        )
        .await
    }

    /// Set/clear chat board priority (`PATCH /{id}/chats/{chat_id}/priority`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn set_chat_priority(
        &self,
        folder_id: &str,
        chat_id: &str,
        priority: Option<&str>,
    ) -> Result<FolderChatPriority, DokkClientError> {
        validate_uuid(folder_id)?;
        validate_uuid(chat_id)?;
        let path = format!(
            "/api/v1/folders/{}/chats/{}/priority",
            encode_path_segment(folder_id),
            encode_path_segment(chat_id)
        );
        let body = serde_json::json!({ "priority": priority });
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(crate::transport::HttpMethod::Patch, path, self.auth.clone())
                .with_body(crate::transport::TransportBody::Json(body)),
        )
        .await
    }
}
