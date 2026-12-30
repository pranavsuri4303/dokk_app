//! `UsersResource` — owned-server `users` domain client.

use std::sync::Arc;

use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::resources::send_json;
use crate::transport::{
    encode_path_segment, HttpMethod, Transport, TransportBody, TransportRequest,
};

use super::types::{UserAdminConfig, UserListQuery, UserListResponse, UserRow, UserUpdateForm};

/// Client for the `users` admin surface and global config.
#[derive(Clone)]
pub struct UsersResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl UsersResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// Admin: paginated, filterable user list (`GET /api/v1/users/`).
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn list_users(
        &self,
        q: &UserListQuery<'_>,
    ) -> Result<UserListResponse, DokkClientError> {
        let mut req = TransportRequest::get("/api/v1/users/", self.auth.clone());
        if let Some(query) = q.query {
            req = req.with_query("query", query);
        }
        if let Some(ob) = q.order_by {
            req = req.with_query("order_by", ob);
        }
        if let Some(dir) = q.direction {
            req = req.with_query("direction", dir);
        }
        if let Some(p) = q.page {
            req = req.with_query("page", p.to_string());
        }
        if let Some(r) = q.role {
            req = req.with_query("role", r);
        }
        if let Some(gid) = q.group_id {
            req = req.with_query("group_id", gid);
        }
        if let Some(a) = q.archived {
            req = req.with_query("archived", if a { "true" } else { "false" });
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Admin: get one user by id (`GET /api/v1/users/{user_id}`).
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn get_user(&self, user_id: &str) -> Result<UserRow, DokkClientError> {
        let path = format!("/api/v1/users/{}", encode_path_segment(user_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Admin: delete a user (`DELETE /api/v1/users/{user_id}`).
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn delete_user(&self, user_id: &str) -> Result<bool, DokkClientError> {
        let path = format!("/api/v1/users/{}", encode_path_segment(user_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(HttpMethod::Delete, path, self.auth.clone()),
        )
        .await
    }

    /// Admin: update user fields (`POST /api/v1/users/{user_id}/update`).
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn update_user(
        &self,
        user_id: &str,
        form: &UserUpdateForm,
    ) -> Result<UserRow, DokkClientError> {
        let path = format!("/api/v1/users/{}/update", encode_path_segment(user_id));
        let body = serde_json::to_value(form).map_err(DokkClientError::from)?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(HttpMethod::Post, path, self.auth.clone())
                .with_body(TransportBody::Json(body)),
        )
        .await
    }

    /// Admin: archive a user (`POST /api/v1/users/{user_id}/archive`).
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn archive_user(&self, user_id: &str) -> Result<UserRow, DokkClientError> {
        let path = format!("/api/v1/users/{}/archive", encode_path_segment(user_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(HttpMethod::Post, path, self.auth.clone()),
        )
        .await
    }

    /// Admin: restore an archived user (`POST /api/v1/users/{user_id}/restore`).
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn restore_user(&self, user_id: &str) -> Result<UserRow, DokkClientError> {
        let path = format!("/api/v1/users/{}/restore", encode_path_segment(user_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(HttpMethod::Post, path, self.auth.clone()),
        )
        .await
    }

    /// Admin: get auth/feature config flags (`GET /api/v1/auths/admin/config`).
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn get_admin_config(&self) -> Result<UserAdminConfig, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/auths/admin/config", self.auth.clone()),
        )
        .await
    }

    /// Admin: update auth/feature config flags (`POST /api/v1/auths/admin/config`).
    ///
    /// Partial body — only provided fields update. Response includes `sessions_revoked: false`.
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn update_admin_config(
        &self,
        config: &UserAdminConfig,
    ) -> Result<UserAdminConfig, DokkClientError> {
        let body = serde_json::to_value(config).map_err(DokkClientError::from)?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post("/api/v1/auths/admin/config", self.auth.clone(), body),
        )
        .await
    }
}
