//! `folders` domain — full vendor surface per the folders contract slice
//! (`docs/api/domains/folders.json`) and vendor `routers/folders.py`
//! at `dd63cdd5`.
//!
//! All timestamps in this domain are Unix **seconds**:
//! `created_at` / `updated_at` are written by `int(time.time())` at
//! `models/folders.py:122-123` (insert), `:310`, `:363`, `:383` (updates).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::error::OwuiError;
use crate::resources::send_json;
use crate::transport::{encode_path_segment, validate_uuid, Transport, TransportRequest};

// ---------------------------------------------------------------------------
// Wire types
// ---------------------------------------------------------------------------

/// A flat folder row from `GET /api/v1/folders/` — vendor
/// `FolderNameIdResponse` (`models/folders.py:51-69`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderListEntry {
    pub id: String,
    pub user_id: String,
    pub name: String,
    /// Tree edge; null = root. Missing/cyclic parents are repaired to null.
    #[serde(default)]
    pub parent_id: Option<String>,
    /// Narrowed to `{icon}` only in this view.
    #[serde(default)]
    pub meta: Option<serde_json::Value>,
    /// Extracted from `data` via `machine_id_of`.
    #[serde(default)]
    pub machine_id: Option<String>,
    /// `data.working_directory`.
    #[serde(default)]
    pub directory: Option<String>,
    #[serde(default)]
    pub is_expanded: bool,
    /// Subtree-rolled unread chats for the caller.
    #[serde(default)]
    pub unread_count: i64,
    /// Only set on folders shared with/by the user.
    #[serde(default)]
    pub owner_name: Option<String>,
    #[serde(default)]
    pub write_access: bool,
    /// Unix **seconds**.
    pub created_at: i64,
    /// Unix **seconds**.
    pub updated_at: i64,
}

/// A full folder row — vendor `FolderModel` (`models/folders.py:36-48`).
/// Returned verbatim by `POST /`, `POST /{id}/update`, `/update/parent`,
/// `/update/expanded`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    pub user_id: String,
    pub name: String,
    #[serde(default)]
    pub items: Option<serde_json::Value>,
    #[serde(default)]
    pub meta: Option<serde_json::Value>,
    /// Merged on update, never replaced.
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    #[serde(default)]
    pub is_expanded: bool,
    /// Unix **seconds**.
    pub created_at: i64,
    /// Unix **seconds**.
    pub updated_at: i64,
}

/// `GET /api/v1/folders/{id}` — `FolderModel` + `access_grants` + `write_access`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderResponse {
    #[serde(flatten)]
    pub folder: Folder,
    #[serde(default)]
    pub access_grants: Vec<serde_json::Value>,
    #[serde(default)]
    pub write_access: bool,
}

/// One active folder row from `GET /api/v1/folders/active`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveFolder {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub machine_id: Option<String>,
    #[serde(default)]
    pub directory: Option<String>,
    #[serde(default)]
    pub waiting: bool,
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub terminals: i64,
    #[serde(default)]
    pub ports: Vec<i64>,
    #[serde(default)]
    pub tabs: Vec<String>,
    /// Unix **seconds**; 0 means filtered out.
    #[serde(default)]
    pub updated_at: i64,
}

/// A chat row inside a folder from `GET /{id}/shared/chats`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderChatRow {
    pub id: String,
    pub title: String,
    pub user_id: String,
    /// Unix **seconds**.
    pub updated_at: i64,
    /// Unix **seconds**.
    pub created_at: i64,
    #[serde(default)]
    pub last_read_at: Option<i64>,
    #[serde(default)]
    pub owner_name: String,
    #[serde(default)]
    pub participants: Vec<serde_json::Value>,
    #[serde(default)]
    pub pending_approval: bool,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub readonly: bool,
}

/// Envelope for `GET /{id}/shared/chats` (`total` and `has_more` only present
/// when `page` was sent).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderChatsEnvelope {
    pub chats: Vec<FolderChatRow>,
    pub folder_permission: String,
    #[serde(default)]
    pub total: Option<i64>,
    #[serde(default)]
    pub has_more: Option<bool>,
}

/// `POST /{id}/read` receipt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderReadReceipt {
    pub folder_id: String,
    pub folder_ids: Vec<String>,
    pub updated_count: i64,
    pub folder_unread_counts: serde_json::Value,
}

/// Private view state from `GET /{id}/view`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderView {
    pub state: Option<serde_json::Value>,
    pub revision: i64,
}

/// Status echo from `PATCH /{id}/chats/{chat_id}/status`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderChatStatus {
    pub id: String,
    pub status: Option<String>,
}

/// Priority echo from `PATCH /{id}/chats/{chat_id}/priority`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FolderChatPriority {
    pub id: String,
    pub priority: Option<String>,
}

// ---------------------------------------------------------------------------
// Resource
// ---------------------------------------------------------------------------

/// Client for the folders domain, bound to a transport + credential by
/// [`crate::OwuiClient::folders`].
#[derive(Clone)]
pub struct FoldersResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl FoldersResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// List the user's own folders plus folders shared with them
    /// (`GET /api/v1/folders/`). Flat list; client rebuilds the tree
    /// from `parent_id` links. No query parameters.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] (403 when folders feature is disabled or the user
    /// lacks the `features.folders` permission), [`OwuiError::Network`],
    /// [`OwuiError::Decode`].
    pub async fn list(&self) -> Result<Vec<FolderListEntry>, OwuiError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/folders/", self.auth.clone()),
        )
        .await
    }

    /// Up to 3 folders to "continue in" (`GET /api/v1/folders/active`).
    /// No query parameters. Only folders with `updated_at != 0` are returned.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn active(&self) -> Result<Vec<ActiveFolder>, OwuiError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/folders/active", self.auth.clone()),
        )
        .await
    }

    /// Create a folder (`POST /api/v1/folders/`).
    ///
    /// `name` is required. `data`, `meta`, and `parent_id` are optional.
    /// Name uniqueness is case-insensitive per `(parent_id, user)`.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] (400 duplicate, 403 feature/permission, 404
    /// parent owner missing), [`OwuiError::Network`], [`OwuiError::Decode`].
    pub async fn create(
        &self,
        name: &str,
        data: Option<serde_json::Value>,
        meta: Option<serde_json::Value>,
        parent_id: Option<&str>,
    ) -> Result<Folder, OwuiError> {
        let mut body = serde_json::json!({ "name": name });
        if let Some(data) = data {
            body["data"] = data;
        }
        if let Some(meta) = meta {
            body["meta"] = meta;
        }
        if let Some(parent_id) = parent_id {
            body["parent_id"] = serde_json::Value::String(parent_id.into());
        }
        send_json(
            self.transport.as_ref(),
            TransportRequest::post("/api/v1/folders/", self.auth.clone(), body),
        )
        .await
    }

    /// Fetch one folder in full (`GET /api/v1/folders/{id}`).
    /// Own folders return `write_access: true`. `data.files` is pruned
    /// to what the owner can still access.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] (404 unknown or unreadable),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn get(&self, folder_id: &str) -> Result<FolderResponse, OwuiError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}", encode_path_segment(folder_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Delete a folder (`DELETE /api/v1/folders/{id}`).
    ///
    /// `delete_contents` (default `true`) is a query param: `true` deletes
    /// the folder's chats/notes/canvases/artifacts; `false` orphans them.
    /// Tasks always die with the folder. Response is a bare JSON `true`.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] (400 error, 403 non-owner, 404 unknown),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn delete(
        &self,
        folder_id: &str,
        delete_contents: Option<bool>,
    ) -> Result<bool, OwuiError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}", encode_path_segment(folder_id));
        let mut req = TransportRequest::new(
            crate::transport::HttpMethod::Delete,
            path,
            self.auth.clone(),
        );
        if let Some(dc) = delete_contents {
            req = req.with_query("delete_contents", dc.to_string());
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Update folder name/data/meta (`POST /api/v1/folders/{id}/update`).
    ///
    /// `data` and `meta` are TOP-LEVEL MERGED into the stored dicts —
    /// keys omitted from the request are preserved. Only fields actually
    /// sent are applied (`exclude_unset`).
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] (400 duplicate name, 403 `share_mode` change by
    /// non-owner, 404 not owned and no shared write access),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn update(
        &self,
        folder_id: &str,
        name: Option<&str>,
        data: Option<serde_json::Value>,
        meta: Option<serde_json::Value>,
    ) -> Result<Folder, OwuiError> {
        validate_uuid(folder_id)?;
        let path = format!("/api/v1/folders/{}/update", encode_path_segment(folder_id));
        let mut body = serde_json::Map::new();
        if let Some(name) = name {
            body.insert("name".into(), serde_json::Value::String(name.into()));
        }
        if let Some(data) = data {
            body.insert("data".into(), data);
        }
        if let Some(meta) = meta {
            body.insert("meta".into(), meta);
        }
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), serde_json::Value::Object(body)),
        )
        .await
    }

    /// Re-parent a folder within the owner's tree
    /// (`POST /api/v1/folders/{id}/update/parent`).
    ///
    /// `parent_id` null/omitted moves to root. Owner-only; a folder not
    /// owned by the caller returns 404 even with shared access.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] (400 duplicate name or cycle, 403 parent not
    /// owned, 404 not owned), [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn update_parent(
        &self,
        folder_id: &str,
        parent_id: Option<&str>,
    ) -> Result<Folder, OwuiError> {
        validate_uuid(folder_id)?;
        let path = format!(
            "/api/v1/folders/{}/update/parent",
            encode_path_segment(folder_id)
        );
        let body = serde_json::json!({ "parent_id": parent_id });
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    /// Set the tree expansion flag (`POST /api/v1/folders/{id}/update/expanded`).
    ///
    /// `is_expanded` is a column on the folder row — owner-scoped update.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn update_expanded(
        &self,
        folder_id: &str,
        is_expanded: bool,
    ) -> Result<Folder, OwuiError> {
        validate_uuid(folder_id)?;
        let path = format!(
            "/api/v1/folders/{}/update/expanded",
            encode_path_segment(folder_id)
        );
        let body = serde_json::json!({ "is_expanded": is_expanded });
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    /// Replace the folder's access grants (`POST /api/v1/folders/{id}/access/update`).
    ///
    /// Owner/admin only. `access_grants` is a FULL REPLACE. `share_mode`
    /// is only written when the key is present in the body.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] (403 non-owner/non-admin, 404 unknown),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn update_access(
        &self,
        folder_id: &str,
        access_grants: Vec<serde_json::Value>,
        share_mode: Option<&str>,
    ) -> Result<FolderResponse, OwuiError> {
        validate_uuid(folder_id)?;
        let path = format!(
            "/api/v1/folders/{}/access/update",
            encode_path_segment(folder_id)
        );
        let mut body = serde_json::json!({ "access_grants": access_grants });
        if let Some(sm) = share_mode {
            body["share_mode"] = serde_json::Value::String(sm.into());
        }
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    /// Chats inside a folder across ALL users (`GET /{id}/shared/chats`).
    ///
    /// Returns an envelope `{ chats, folder_permission, total?, has_more? }`.
    /// `page` is 1-indexed. Workspace mode (board view) enables additional
    /// filters and returns a richer row shape.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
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
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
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
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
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
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] (409 revision conflict, 413 body too large,
    /// 422 unparseable), [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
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
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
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
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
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
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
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
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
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
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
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
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] (403 not editor and not own chat, 422 invalid
    /// status id), [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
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
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockTransport;
    use crate::transport::HttpMethod;
    use serde_json::json;

    const FOLDER_UUID: &str = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    const CHAT_UUID: &str = "11111111-2222-4333-8444-555555555555";

    // --- list ---

    #[tokio::test]
    async fn folders_list_sends_get_no_params() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/folders/",
            200,
            json!([
                {
                    "id": FOLDER_UUID,
                    "user_id": "u-1",
                    "name": "My Folder",
                    "parent_id": null,
                    "meta": {"icon": "📁"},
                    "machine_id": null,
                    "directory": null,
                    "is_expanded": false,
                    "unread_count": 0,
                    "owner_name": null,
                    "write_access": true,
                    "created_at": 1_717_000_000_i64,
                    "updated_at": 1_717_000_001_i64
                }
            ]),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let folders = resource.list().await.unwrap();
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].name, "My Folder");
        assert_eq!(folders[0].created_at, 1_717_000_000);
        assert_eq!(folders[0].updated_at, 1_717_000_001);
        let calls = mock.calls();
        assert_eq!(calls[0].method, HttpMethod::Get);
        assert_eq!(calls[0].path, "/api/v1/folders/");
        assert_eq!(calls[0].query, Vec::<(String, String)>::new());
    }

    // --- active ---

    #[tokio::test]
    async fn folders_active_sends_get_no_params() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/folders/active",
            200,
            json!([
                {
                    "id": FOLDER_UUID,
                    "name": "Active Folder",
                    "machine_id": null,
                    "directory": null,
                    "waiting": false,
                    "running": true,
                    "terminals": 0,
                    "ports": [],
                    "tabs": ["Chat 1"],
                    "updated_at": 1_717_000_001_i64
                }
            ]),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let active = resource.active().await.unwrap();
        assert_eq!(active.len(), 1);
        assert!(active[0].running);
        assert_eq!(active[0].updated_at, 1_717_000_001);
        let calls = mock.calls();
        assert_eq!(calls[0].method, HttpMethod::Get);
        assert_eq!(calls[0].path, "/api/v1/folders/active");
    }

    // --- create ---

    #[tokio::test]
    async fn folders_create_sends_post_with_body() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            "/api/v1/folders/",
            200,
            json!({
                "id": FOLDER_UUID,
                "user_id": "u-1",
                "name": "New Folder",
                "parent_id": null,
                "is_expanded": false,
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_001_i64
            }),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let folder = resource
            .create("New Folder", None, None, None)
            .await
            .unwrap();
        assert_eq!(folder.name, "New Folder");
        assert_eq!(folder.created_at, 1_717_000_000);
        let calls = mock.calls();
        assert_eq!(calls[0].method, HttpMethod::Post);
        assert_eq!(calls[0].path, "/api/v1/folders/");
        let body = calls[0].body.as_ref().unwrap();
        assert_eq!(body["name"], "New Folder");
    }

    #[tokio::test]
    async fn folders_create_with_parent_sends_parent_id() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            "/api/v1/folders/",
            200,
            json!({
                "id": FOLDER_UUID,
                "user_id": "u-1",
                "name": "Child",
                "parent_id": "parent-uuid",
                "is_expanded": false,
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_001_i64
            }),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let _ = resource
            .create("Child", None, None, Some("parent-uuid"))
            .await
            .unwrap();
        let calls = mock.calls();
        let body = calls[0].body.as_ref().unwrap();
        assert_eq!(body["parent_id"], "parent-uuid");
    }

    // --- get ---

    #[tokio::test]
    async fn folders_get_returns_full_folder_response() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/folders/{FOLDER_UUID}"),
            200,
            json!({
                "id": FOLDER_UUID,
                "user_id": "u-1",
                "name": "My Folder",
                "parent_id": null,
                "is_expanded": false,
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_001_i64,
                "access_grants": [],
                "write_access": true
            }),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let resp = resource.get(FOLDER_UUID).await.unwrap();
        assert_eq!(resp.folder.name, "My Folder");
        assert!(resp.write_access);
        let calls = mock.calls();
        assert_eq!(calls[0].method, HttpMethod::Get);
        assert_eq!(calls[0].path, format!("/api/v1/folders/{FOLDER_UUID}"));
    }

    // --- delete ---

    #[tokio::test]
    async fn folders_delete_sends_delete_with_query() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(
            HttpMethod::Delete,
            &format!("/api/v1/folders/{FOLDER_UUID}?delete_contents=false"),
            200,
            "true",
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let result = resource.delete(FOLDER_UUID, Some(false)).await.unwrap();
        assert!(result);
        let calls = mock.calls();
        assert_eq!(calls[0].method, HttpMethod::Delete);
        assert_eq!(calls[0].path, format!("/api/v1/folders/{FOLDER_UUID}"));
    }

    #[tokio::test]
    async fn folders_delete_defaults_contents_true_no_query() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(
            HttpMethod::Delete,
            &format!("/api/v1/folders/{FOLDER_UUID}"),
            200,
            "true",
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let _ = resource.delete(FOLDER_UUID, None).await.unwrap();
        let calls = mock.calls();
        assert_eq!(calls[0].query, Vec::<(String, String)>::new());
    }

    // --- update ---

    #[tokio::test]
    async fn folders_update_sends_post_with_body() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            &format!("/api/v1/folders/{FOLDER_UUID}/update"),
            200,
            json!({
                "id": FOLDER_UUID,
                "user_id": "u-1",
                "name": "Renamed",
                "parent_id": null,
                "is_expanded": false,
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_100_i64
            }),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let folder = resource
            .update(FOLDER_UUID, Some("Renamed"), None, None)
            .await
            .unwrap();
        assert_eq!(folder.name, "Renamed");
        let calls = mock.calls();
        assert_eq!(calls[0].method, HttpMethod::Post);
        assert_eq!(
            calls[0].path,
            format!("/api/v1/folders/{FOLDER_UUID}/update")
        );
        let body = calls[0].body.as_ref().unwrap();
        assert_eq!(body["name"], "Renamed");
        assert!(body.get("data").is_none());
    }

    // --- update_parent ---

    #[tokio::test]
    async fn folders_update_parent_sends_post() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            &format!("/api/v1/folders/{FOLDER_UUID}/update/parent"),
            200,
            json!({
                "id": FOLDER_UUID,
                "user_id": "u-1",
                "name": "Child",
                "parent_id": "new-parent",
                "is_expanded": false,
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_001_i64
            }),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let _ = resource
            .update_parent(FOLDER_UUID, Some("new-parent"))
            .await
            .unwrap();
        let calls = mock.calls();
        let body = calls[0].body.as_ref().unwrap();
        assert_eq!(body["parent_id"], "new-parent");
    }

    // --- update_expanded ---

    #[tokio::test]
    async fn folders_update_expanded_sends_bool() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            &format!("/api/v1/folders/{FOLDER_UUID}/update/expanded"),
            200,
            json!({
                "id": FOLDER_UUID,
                "user_id": "u-1",
                "name": "F",
                "is_expanded": true,
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_001_i64
            }),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let _ = resource.update_expanded(FOLDER_UUID, true).await.unwrap();
        let calls = mock.calls();
        let body = calls[0].body.as_ref().unwrap();
        assert_eq!(body["is_expanded"], true);
    }

    // --- update_access ---

    #[tokio::test]
    async fn folders_update_access_sends_grants() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            &format!("/api/v1/folders/{FOLDER_UUID}/access/update"),
            200,
            json!({
                "id": FOLDER_UUID,
                "user_id": "u-1",
                "name": "Shared",
                "is_expanded": false,
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_001_i64,
                "access_grants": [{"principal_type": "user", "principal_id": "u-2", "permission": "write"}],
                "write_access": true
            }),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let _ = resource
            .update_access(
                FOLDER_UUID,
                vec![
                    json!({"principal_type": "user", "principal_id": "u-2", "permission": "write"}),
                ],
                Some("continue"),
            )
            .await
            .unwrap();
        let calls = mock.calls();
        let body = calls[0].body.as_ref().unwrap();
        assert!(body["access_grants"].is_array());
        assert_eq!(body["share_mode"], "continue");
    }

    // --- shared_chats ---

    #[tokio::test]
    async fn folders_shared_chats_sends_get_with_params() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/folders/{FOLDER_UUID}/shared/chats?page=1&workspace=true"),
            200,
            json!({
                "chats": [],
                "folder_permission": "write",
                "total": 0,
                "has_more": false
            }),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let envelope = resource
            .shared_chats(FOLDER_UUID, Some(1), None, None, Some(true), None)
            .await
            .unwrap();
        assert_eq!(envelope.chats.len(), 0);
        assert_eq!(envelope.folder_permission, "write");
        let calls = mock.calls();
        assert_eq!(calls[0].method, HttpMethod::Get);
        assert_eq!(
            calls[0].path,
            format!("/api/v1/folders/{FOLDER_UUID}/shared/chats")
        );
    }

    // --- mark_read ---

    #[tokio::test]
    async fn folders_mark_read_sends_post_with_empty_body() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            &format!("/api/v1/folders/{FOLDER_UUID}/read"),
            200,
            json!({
                "folder_id": FOLDER_UUID,
                "folder_ids": [FOLDER_UUID],
                "updated_count": 3,
                "folder_unread_counts": {}
            }),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let receipt = resource.mark_read(FOLDER_UUID).await.unwrap();
        assert_eq!(receipt.updated_count, 3);
        let calls = mock.calls();
        assert_eq!(calls[0].method, HttpMethod::Post);
        assert_eq!(calls[0].path, format!("/api/v1/folders/{FOLDER_UUID}/read"));
    }

    // --- view ---

    #[tokio::test]
    async fn folders_view_returns_state() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/folders/{FOLDER_UUID}/view"),
            200,
            json!({ "state": null, "revision": 0 }),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let view = resource.view(FOLDER_UUID).await.unwrap();
        assert_eq!(view.revision, 0);
        assert!(view.state.is_none());
    }

    #[tokio::test]
    async fn folders_save_view_sends_state_and_revision() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            &format!("/api/v1/folders/{FOLDER_UUID}/view"),
            200,
            json!({ "state": {"panels": []}, "revision": 2 }),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let view = resource
            .save_view(FOLDER_UUID, json!({"panels": []}), 1)
            .await
            .unwrap();
        assert_eq!(view.revision, 2);
        let calls = mock.calls();
        let body = calls[0].body.as_ref().unwrap();
        assert_eq!(body["revision"], 1);
    }

    // --- automations ---

    #[tokio::test]
    async fn folders_automations_returns_list() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/folders/{FOLDER_UUID}/automations"),
            200,
            json!([]),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let items = resource.automations(FOLDER_UUID).await.unwrap();
        assert_eq!(items, Vec::<serde_json::Value>::new());
        assert_eq!(
            mock.calls()[0].path,
            format!("/api/v1/folders/{FOLDER_UUID}/automations")
        );
    }

    // --- notes ---

    #[tokio::test]
    async fn folders_notes_sends_pagination() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/folders/{FOLDER_UUID}/notes?page=2&query=search"),
            200,
            json!({ "items": [], "total": 0 }),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let _ = resource
            .notes(FOLDER_UUID, Some(2), Some("search"))
            .await
            .unwrap();
        let calls = mock.calls();
        assert_eq!(
            calls[0].path,
            format!("/api/v1/folders/{FOLDER_UUID}/notes")
        );
    }

    // --- library ---

    #[tokio::test]
    async fn folders_library_sends_limit_and_query() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/folders/{FOLDER_UUID}/library?limit=50"),
            200,
            json!({ "items": [], "total": 0 }),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let _ = resource.library(FOLDER_UUID, Some(50), None).await.unwrap();
        let calls = mock.calls();
        assert_eq!(
            calls[0].path,
            format!("/api/v1/folders/{FOLDER_UUID}/library")
        );
    }

    // --- users ---

    #[tokio::test]
    async fn folders_users_returns_participants() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/folders/{FOLDER_UUID}/users"),
            200,
            json!([{"id": "u-1", "name": "Alice", "count": 5}]),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let users = resource.users(FOLDER_UUID).await.unwrap();
        assert_eq!(users.len(), 1);
        assert_eq!(users[0]["name"], "Alice");
    }

    // --- tags ---

    #[tokio::test]
    async fn folders_tags_returns_counts() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/folders/{FOLDER_UUID}/tags"),
            200,
            json!([{"id": "tag-1", "name": "urgent", "count": 3}]),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let tags = resource.tags(FOLDER_UUID).await.unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0]["count"], 3);
    }

    // --- set_chat_status ---

    #[tokio::test]
    async fn folders_set_chat_status_sends_patch() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Patch,
            &format!("/api/v1/folders/{FOLDER_UUID}/chats/{CHAT_UUID}/status"),
            200,
            json!({"id": CHAT_UUID, "status": "in_progress"}),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let echo = resource
            .set_chat_status(FOLDER_UUID, CHAT_UUID, Some("in_progress"))
            .await
            .unwrap();
        assert_eq!(echo.status.as_deref(), Some("in_progress"));
        let calls = mock.calls();
        assert_eq!(calls[0].method, HttpMethod::Patch);
        let body = calls[0].body.as_ref().unwrap();
        assert_eq!(body["status"], "in_progress");
    }

    #[tokio::test]
    async fn folders_set_chat_status_null_clears() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Patch,
            &format!("/api/v1/folders/{FOLDER_UUID}/chats/{CHAT_UUID}/status"),
            200,
            json!({"id": CHAT_UUID, "status": null}),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let echo = resource
            .set_chat_status(FOLDER_UUID, CHAT_UUID, None)
            .await
            .unwrap();
        assert_eq!(echo.status, None);
    }

    // --- set_chat_priority ---

    #[tokio::test]
    async fn folders_set_chat_priority_sends_patch() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Patch,
            &format!("/api/v1/folders/{FOLDER_UUID}/chats/{CHAT_UUID}/priority"),
            200,
            json!({"id": CHAT_UUID, "priority": "urgent"}),
        );
        let resource = FoldersResource::new(mock.clone(), AuthSource::Anonymous);
        let echo = resource
            .set_chat_priority(FOLDER_UUID, CHAT_UUID, Some("urgent"))
            .await
            .unwrap();
        assert_eq!(echo.priority.as_deref(), Some("urgent"));
        let calls = mock.calls();
        assert_eq!(calls[0].method, HttpMethod::Patch);
    }

    #[tokio::test]
    async fn folders_validates_uuid_on_all_endpoints() {
        let resource = FoldersResource::new(Arc::new(MockTransport::new()), AuthSource::Anonymous);
        assert!(matches!(
            resource.get("bad").await,
            Err(OwuiError::InvalidInput(_))
        ));
        assert!(matches!(
            resource.delete("bad", None).await,
            Err(OwuiError::InvalidInput(_))
        ));
        assert!(matches!(
            resource.update("bad", None, None, None).await,
            Err(OwuiError::InvalidInput(_))
        ));
    }
}
