//! Chats domain — vendor surface per `routers/chats.py` at `dd63cdd5`.
#![allow(missing_docs)]

mod types;

#[allow(unused_imports)]
pub use types::{ChatChild, ChatForm, ChatListEntry, ChatStatus, SortDir, CHATS_PATH};

use std::sync::Arc;

use crate::auth::AuthSource;
use crate::chats::ChatDoc;
use crate::error::DokkClientError;
use crate::resources::send_json;
use crate::transport::{encode_path_segment, validate_uuid, Transport, TransportRequest};

#[derive(Clone)]
pub struct ChatsResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

#[allow(missing_docs)]
impl ChatsResource {
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// List chat summaries (`GET /api/v1/chats/`).
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn list(&self) -> Result<Vec<ChatListEntry>, DokkClientError> {
        self.list_page(None, None).await
    }

    /// List by `page` (1-indexed) and `limit` (≤ 60).
    /// # Errors
    /// As [`ChatsResource::list`]. Also [`DokkClientError::InvalidInput`] for
    /// `page == 0` or `limit` outside `1..=60`.
    pub async fn list_page(
        &self,
        page: Option<u32>,
        limit: Option<u32>,
    ) -> Result<Vec<ChatListEntry>, DokkClientError> {
        self.list_with_params(page, limit, None, None, None, None, None)
            .await
    }

    /// Full-parameter listing.
    /// # Errors
    /// As [`ChatsResource::list_page`].
    #[allow(clippy::too_many_arguments)]
    pub async fn list_with_params(
        &self,
        page: Option<u32>,
        limit: Option<u32>,
        include_pinned: Option<bool>,
        include_folders: Option<bool>,
        sort_by: Option<&str>,
        sort_dir: Option<SortDir>,
        status: Option<ChatStatus>,
    ) -> Result<Vec<ChatListEntry>, DokkClientError> {
        if page == Some(0) {
            return Err(DokkClientError::InvalidInput("page must be >= 1".into()));
        }
        if let Some(limit) = limit {
            if !(1..=60).contains(&limit) {
                return Err(DokkClientError::InvalidInput(
                    "limit must be between 1 and 60".into(),
                ));
            }
        }
        let mut req = TransportRequest::get(CHATS_PATH, self.auth.clone());
        if let Some(page) = page {
            req = req.with_query("page", page.to_string());
        }
        if let Some(limit) = limit {
            req = req.with_query("limit", limit.to_string());
        }
        if let Some(include_pinned) = include_pinned {
            if include_pinned {
                req = req.with_query("include_pinned", "true");
            }
        }
        if let Some(include_folders) = include_folders {
            if include_folders {
                req = req.with_query("include_folders", "true");
            }
        }
        if let Some(sort_by) = sort_by {
            req = req.with_query("sort_by", sort_by);
        }
        if let Some(sort_dir) = sort_dir {
            req = req.with_query("sort_dir", sort_dir.as_str());
        }
        if let Some(status) = status {
            req = req.with_query("status", status.as_str());
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Pinned, non-archived chats (`GET /api/v1/chats/pinned`).
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn list_pinned(&self) -> Result<Vec<ChatListEntry>, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/chats/pinned", self.auth.clone()),
        )
        .await
    }

    /// Create chat from [`ChatForm`] (`POST /api/v1/chats/new`). Server assigns id.
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn create(&self, form: &ChatForm) -> Result<ChatDoc, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(
                "/api/v1/chats/new",
                self.auth.clone(),
                serde_json::to_value(form)?,
            ),
        )
        .await
    }

    /// Fetch full chat document, DAG included.
    /// # Errors
    /// As [`ChatsResource::list`], plus [`DokkClientError::InvalidInput`] for
    /// a non-UUID chat id.
    pub async fn get(&self, chat_id: &str) -> Result<ChatDoc, DokkClientError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Merge-update (`POST /api/v1/chats/{id}`, NOT PATCH).
    /// # Errors
    /// [`DokkClientError::Http`] (401 for unknown/non-owned chat),
    /// [`DokkClientError::Network`], [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn update(&self, chat_id: &str, form: &ChatForm) -> Result<ChatDoc, DokkClientError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), serde_json::to_value(form)?),
        )
        .await
    }

    /// Delete a chat (`DELETE /api/v1/chats/{id}`).
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn delete(&self, chat_id: &str) -> Result<bool, DokkClientError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(
                crate::transport::HttpMethod::Delete,
                path,
                self.auth.clone(),
            ),
        )
        .await
    }

    /// Query pin state (`GET /api/v1/chats/{id}/pinned`).
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn pinned_status(&self, chat_id: &str) -> Result<Option<bool>, DokkClientError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/pinned", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Toggle the chat pin (`POST /api/v1/chats/{id}/pin`).
    /// # Errors
    /// [`DokkClientError::Http`] (401 when caller is not the chat owner),
    /// [`DokkClientError::Network`], [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn toggle_pin(&self, chat_id: &str) -> Result<ChatDoc, DokkClientError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/pin", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), serde_json::json!({})),
        )
        .await
    }

    /// Subagents, processes, timers (`GET /api/v1/chats/{id}/children`).
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn children(&self, chat_id: &str) -> Result<Vec<ChatChild>, DokkClientError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/children", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Move chat into/out of folder (`POST /api/v1/chats/{id}/folder`).
    /// # Errors
    /// [`DokkClientError::Http`] (401 for unauthorized move, 404 for unwritable
    /// target), [`DokkClientError::Network`], [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn move_to_folder(
        &self,
        chat_id: &str,
        folder_id: Option<&str>,
    ) -> Result<ChatDoc, DokkClientError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/folder", encode_path_segment(chat_id));
        let body = serde_json::json!({ "folder_id": folder_id });
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    /// Update generation params (`PATCH /api/v1/chats/{id}/params`).
    /// # Errors
    /// [`DokkClientError::Http`] (401 not-owner, 404 unknown chat),
    /// [`DokkClientError::Network`], [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn update_params(
        &self,
        chat_id: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, DokkClientError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/params", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(crate::transport::HttpMethod::Patch, path, self.auth.clone())
                .with_body(crate::transport::TransportBody::Json(params)),
        )
        .await
    }

    /// Update chat tag color (`PATCH /api/v1/chats/{id}/tags`).
    /// # Errors
    /// [`DokkClientError::Http`] (403 when the tag is not on the chat),
    /// [`DokkClientError::Network`], [`DokkClientError::Decode`],
    /// [`DokkClientError::InvalidInput`] for a non-UUID id.
    pub async fn update_tags(
        &self,
        chat_id: &str,
        name: &str,
        color: &str,
    ) -> Result<Vec<serde_json::Value>, DokkClientError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/tags", encode_path_segment(chat_id));
        let body = serde_json::json!({ "name": name, "color": color });
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(crate::transport::HttpMethod::Patch, path, self.auth.clone())
                .with_body(crate::transport::TransportBody::Json(body)),
        )
        .await
    }
}

#[cfg(test)]
mod tests;
