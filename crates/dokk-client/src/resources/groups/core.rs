use std::sync::Arc;

use serde_json::json;

use super::types::{
    GroupCreateForm, GroupExportResponse, GroupInfoResponse, GroupResponse, GroupUpdateForm,
};
use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::resources::send_json;
use crate::transport::{
    encode_path_segment, validate_uuid, HttpMethod, Transport, TransportRequest,
};

/// Client for the `groups` domain, bound to a transport + credential by
/// [`crate::DokkClient::groups`].
#[derive(Clone)]
pub struct GroupsResource {
    pub(super) transport: Arc<dyn Transport>,
    pub(super) auth: AuthSource,
}

impl GroupsResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// List groups (`GET /api/v1/groups/`).
    /// Pass `share = Some(false)` to filter to non-shared groups (pending DDL —
    /// the owned server returns an empty list until the `groups.data.config.share`
    /// column lands; `routers/groups.py:107-110`).
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn list(&self, share: Option<bool>) -> Result<Vec<GroupResponse>, DokkClientError> {
        let mut req = TransportRequest::get("/api/v1/groups/", self.auth.clone());
        if let Some(s) = share {
            req = req.with_query("share", s.to_string());
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Create a group (`POST /api/v1/groups/create`). Admin only.
    /// # Errors
    /// [`DokkClientError::Http`] (403 non-admin, 404 parent not found, 422 invalid), [`DokkClientError::Network`], [`DokkClientError::Decode`].
    pub async fn create(&self, form: &GroupCreateForm) -> Result<GroupResponse, DokkClientError> {
        let body = serde_json::to_value(form)?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post("/api/v1/groups/create", self.auth.clone(), body),
        )
        .await
    }

    /// Fetch one group (`GET /api/v1/groups/id/{id}`). Admin only.
    /// # Errors
    /// [`DokkClientError::Http`] (403 non-admin, 404 not found), [`DokkClientError::Network`], [`DokkClientError::Decode`], [`DokkClientError::InvalidInput`].
    pub async fn get(&self, id: &str) -> Result<GroupResponse, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/groups/id/{}", encode_path_segment(id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Fetch group info (`GET /api/v1/groups/id/{id}/info`).
    /// Non-admins may call this only for groups they are a member of; non-members
    /// get a 404 (Dokk hides group existence from non-members).
    /// # Errors
    /// [`DokkClientError::Http`] (404 not found or not a member), [`DokkClientError::Network`], [`DokkClientError::Decode`], [`DokkClientError::InvalidInput`].
    pub async fn get_info(&self, id: &str) -> Result<GroupInfoResponse, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/groups/id/{}/info", encode_path_segment(id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Export group with direct member ids (`GET /api/v1/groups/id/{id}/export`). Admin only.
    /// # Errors
    /// [`DokkClientError::Http`] (403 non-admin, 404 not found), [`DokkClientError::Network`], [`DokkClientError::Decode`], [`DokkClientError::InvalidInput`].
    pub async fn export(&self, id: &str) -> Result<GroupExportResponse, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/groups/id/{}/export", encode_path_segment(id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Update a group (`POST /api/v1/groups/id/{id}/update`). Admin only.
    /// `form.parent_group_id` is tri-state: omit to keep, `Some(None)` for root,
    /// `Some(Some(id))` to reparent.
    /// # Errors
    /// [`DokkClientError::Http`] (403 non-admin, 404 not found, 422 cycle/invalid), [`DokkClientError::Network`], [`DokkClientError::Decode`], [`DokkClientError::InvalidInput`].
    pub async fn update(
        &self,
        id: &str,
        form: &GroupUpdateForm,
    ) -> Result<GroupResponse, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/groups/id/{}/update", encode_path_segment(id));
        let body = serde_json::to_value(form)?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    /// Add users to a group (`POST /api/v1/groups/id/{id}/users/add`). Admin only.
    /// Unknown user ids are silently dropped. Returns updated group.
    /// # Errors
    /// [`DokkClientError::Http`] (403 non-admin, 404 not found), [`DokkClientError::Network`], [`DokkClientError::Decode`], [`DokkClientError::InvalidInput`].
    pub async fn add_users(
        &self,
        id: &str,
        user_ids: &[&str],
    ) -> Result<GroupResponse, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/groups/id/{}/users/add", encode_path_segment(id));
        let body = json!({ "user_ids": user_ids });
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    /// Remove users from a group (`POST /api/v1/groups/id/{id}/users/remove`). Admin only.
    /// # Errors
    /// [`DokkClientError::Http`] (403 non-admin, 404 not found), [`DokkClientError::Network`], [`DokkClientError::Decode`], [`DokkClientError::InvalidInput`].
    pub async fn remove_users(
        &self,
        id: &str,
        user_ids: &[&str],
    ) -> Result<GroupResponse, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/groups/id/{}/users/remove", encode_path_segment(id));
        let body = json!({ "user_ids": user_ids });
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    /// Delete a group (`DELETE /api/v1/groups/id/{id}/delete`). Admin only.
    /// Also removes all access grants for the group as principal.
    /// # Errors
    /// [`DokkClientError::Http`] (403 non-admin, 404 not found), [`DokkClientError::Network`], [`DokkClientError::Decode`], [`DokkClientError::InvalidInput`].
    pub async fn delete(&self, id: &str) -> Result<bool, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/groups/id/{}/delete", encode_path_segment(id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(HttpMethod::Delete, path, self.auth.clone()),
        )
        .await
    }
}
