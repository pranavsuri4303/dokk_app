use super::super::types::{
    FolderChatPriority, FolderChatStatus, FolderChatsEnvelope, FolderReadReceipt, FolderView,
};
use crate::error::OwuiError;
use crate::resources::send_json;
use crate::transport::{encode_path_segment, validate_uuid, TransportRequest};

impl super::FoldersResource {
    /// Chats inside a folder across ALL users (`GET /{id}/shared/chats`).
    ///
    /// Returns an envelope `{ chats, folder_permission, total?, has_more? }`.
    /// `page` is 1-indexed. Workspace mode (board view) enables additional
    /// filters and returns a richer row shape.
    ///
    /// # Errors
    ///
    /// [`OwuiError`]
    #[allow(clippy::too_many_arguments)]
    pub async fn shared_chats(
        &self,
        folder_id: &str,
        page: Option<u32>,
        sort_by: Option<&str>,
        sort_dir: Option<&str>,
        workspace: Option<bool>,
        search: Option<&str>,
    ) -> Result<FolderChatsEnvelope, OwuiError> {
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

    /// Mark the folder subtree read (`POST /{id}/read`).
    /// No request body. Returns the recomputed unread map.
    ///
    /// # Errors
    ///
    /// [`OwuiError`]
    pub async fn mark_read(&self, folder_id: &str) -> Result<FolderReadReceipt, OwuiError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}/read", encode_path_segment(folder_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), serde_json::json!({})),
        )
        .await
    }

    /// Get the caller's private folder board/list view state
    /// (`GET /{id}/view`).
    ///
    /// # Errors
    ///
    /// [`OwuiError`]
    pub async fn view(&self, folder_id: &str) -> Result<FolderView, OwuiError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}/view", encode_path_segment(folder_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Save the caller's private view state (`POST /{id}/view`).
    ///
    /// Body: `{ "state": <object>, "revision": <int> }`. Optimistic revision
    /// control — a stale revision returns HTTP 409 with the current view.
    #[allow(clippy::missing_errors_doc)]
    pub async fn save_view(
        &self,
        folder_id: &str,
        state: serde_json::Value,
        revision: i64,
    ) -> Result<FolderView, OwuiError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}/view", encode_path_segment(folder_id));
        let body = serde_json::json!({ "state": state, "revision": revision });
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    /// Automations bound to the folder (`GET /{id}/automations`).
    /// Read-only listing; mutations belong to the automations domain.
    ///
    /// # Errors
    ///
    /// [`OwuiError`]
    pub async fn automations(&self, folder_id: &str) -> Result<Vec<serde_json::Value>, OwuiError> {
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

    /// Notes inside the folder (`GET /{id}/notes`).
    /// Paginated (50/page), with optional `query` search text.
    ///
    /// # Errors
    ///
    /// [`OwuiError`]
    pub async fn notes(
        &self,
        folder_id: &str,
        page: Option<u32>,
        query: Option<&str>,
    ) -> Result<serde_json::Value, OwuiError> {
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

    /// Folder's notes+canvases+artifacts (`GET /{id}/library`).
    /// Last-changed-first list with optional `limit` (default 50) and `query`.
    ///
    /// # Errors
    ///
    /// [`OwuiError`]
    pub async fn library(
        &self,
        folder_id: &str,
        limit: Option<u32>,
        query: Option<&str>,
    ) -> Result<serde_json::Value, OwuiError> {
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

    /// Chat participants in the folder (`GET /{id}/users`).
    /// Returns `[{id, name, count}, ...]` for filter chips.
    ///
    /// # Errors
    ///
    /// [`OwuiError`]
    pub async fn users(&self, folder_id: &str) -> Result<Vec<serde_json::Value>, OwuiError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}/users", encode_path_segment(folder_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Tags used in the folder's chats with counts (`GET /{id}/tags`).
    ///
    /// # Errors
    ///
    /// [`OwuiError`]
    pub async fn tags(&self, folder_id: &str) -> Result<Vec<serde_json::Value>, OwuiError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}/tags", encode_path_segment(folder_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Set/clear a chat's folder-board status
    /// (`PATCH /{id}/chats/{chat_id}/status`).
    ///
    /// Body `{ "status": "<id>" | null }`. `null` clears. The value must be
    /// one of the folder's `meta.statuses` ids.
    #[allow(clippy::missing_errors_doc)]
    pub async fn set_chat_status(
        &self,
        folder_id: &str,
        chat_id: &str,
        status: Option<&str>,
    ) -> Result<FolderChatStatus, OwuiError> {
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

    /// Set/clear a chat's folder-board priority
    /// (`PATCH /{id}/chats/{chat_id}/priority`).
    ///
    /// Body `{ "priority": "urgent"|"high"|"medium"|"low"|null }`. `null`
    /// clears. Same editor/owner gating as status.
    ///
    /// # Errors
    ///
    /// [`OwuiError`]
    pub async fn set_chat_priority(
        &self,
        folder_id: &str,
        chat_id: &str,
        priority: Option<&str>,
    ) -> Result<FolderChatPriority, OwuiError> {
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
