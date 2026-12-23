use std::sync::Arc;

use super::types::{ActiveFolder, Folder, FolderListEntry, FolderResponse};
use crate::auth::AuthSource;
use crate::error::OwuiError;
use crate::resources::send_json;
use crate::transport::{encode_path_segment, validate_uuid, Transport, TransportRequest};

/// Client for the folders domain, bound to a transport + credential by
/// [`crate::OwuiClient::folders`].
#[derive(Clone)]
pub struct FoldersResource {
    pub(super) transport: Arc<dyn Transport>,
    pub(super) auth: AuthSource,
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
    #[allow(clippy::missing_errors_doc)]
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
    /// [`OwuiError`]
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
    #[allow(clippy::missing_errors_doc)]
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
    #[allow(clippy::missing_errors_doc)]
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
    #[allow(clippy::missing_errors_doc)]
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
    #[allow(clippy::missing_errors_doc)]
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
    #[allow(clippy::missing_errors_doc)]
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
    /// [`OwuiError`]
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
    #[allow(clippy::missing_errors_doc)]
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
}
