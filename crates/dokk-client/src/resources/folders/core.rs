use std::sync::Arc;

use super::types::{ActiveFolder, Folder, FolderListEntry, FolderResponse};
use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::resources::send_json;
use crate::transport::{encode_path_segment, validate_uuid, Transport, TransportRequest};

/// Client for the folders domain.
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

    /// List folders (`GET /api/v1/folders/`). Flat list; client rebuilds tree.
    ///
    /// # Errors
    /// [`DokkClientError::Http`] (403 when folders feature is disabled),
    /// [`DokkClientError::Network`], [`DokkClientError::Decode`].
    pub async fn list(&self) -> Result<Vec<FolderListEntry>, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/folders/", self.auth.clone()),
        )
        .await
    }

    /// Active folders (`GET /api/v1/folders/active`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn active(&self) -> Result<Vec<ActiveFolder>, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/folders/active", self.auth.clone()),
        )
        .await
    }

    /// Create a folder (`POST /api/v1/folders/`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] (400 duplicate, 403 feature/permission, 404
    /// parent owner missing), [`DokkClientError::Network`], [`DokkClientError::Decode`].
    pub async fn create(
        &self,
        name: &str,
        data: Option<serde_json::Value>,
        meta: Option<serde_json::Value>,
        parent_id: Option<&str>,
    ) -> Result<Folder, DokkClientError> {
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

    /// Fetch one folder (`GET /api/v1/folders/{id}`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] (404 unknown or unreadable),
    /// [`DokkClientError::Network`], [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn get(&self, folder_id: &str) -> Result<FolderResponse, DokkClientError> {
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
    /// # Errors
    /// [`DokkClientError::Http`] (400 error, 403 non-owner, 404 unknown),
    /// [`DokkClientError::Network`], [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn delete(
        &self,
        folder_id: &str,
        delete_contents: Option<bool>,
    ) -> Result<bool, DokkClientError> {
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
    /// # Errors
    /// [`DokkClientError::Http`] (400 duplicate name, 403 `share_mode` change,
    /// 404 not owned and no shared write access),
    /// [`DokkClientError::Network`], [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn update(
        &self,
        folder_id: &str,
        name: Option<&str>,
        data: Option<serde_json::Value>,
        meta: Option<serde_json::Value>,
    ) -> Result<Folder, DokkClientError> {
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

    /// Re-parent a folder (`POST /api/v1/folders/{id}/update/parent`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] (400 duplicate name or cycle, 403 parent not
    /// owned, 404 not owned), [`DokkClientError::Network`], [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn update_parent(
        &self,
        folder_id: &str,
        parent_id: Option<&str>,
    ) -> Result<Folder, DokkClientError> {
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

    /// Set tree expansion flag (`POST /api/v1/folders/{id}/update/expanded`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn update_expanded(
        &self,
        folder_id: &str,
        is_expanded: bool,
    ) -> Result<Folder, DokkClientError> {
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

    /// Replace access grants (`POST /api/v1/folders/{id}/access/update`).
    ///
    /// # Errors
    /// [`DokkClientError::Http`] (403 non-owner/non-admin, 404 unknown),
    /// [`DokkClientError::Network`], [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn update_access(
        &self,
        folder_id: &str,
        access_grants: Vec<serde_json::Value>,
        share_mode: Option<&str>,
    ) -> Result<FolderResponse, DokkClientError> {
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
