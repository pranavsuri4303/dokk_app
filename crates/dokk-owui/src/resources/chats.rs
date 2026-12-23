//! Chats domain: full vendor surface per the chats contract slice
//! (`docs/api/domains/chats.json`) and vendor `routers/chats.py`
//! at `dd63cdd5`.
//!
//! Rule 1: the full chat document carries the UUID-keyed history DAG;
//! flattening lives in [`crate::chats`] and happens before anything crosses
//! `UniFFI`.

mod types;

#[allow(unused_imports)]
pub use types::{ChatChild, ChatForm, ChatListEntry, ChatStatus, SortDir, CHATS_PATH};

use std::sync::Arc;

use crate::auth::AuthSource;
use crate::chats::ChatDoc;
use crate::error::OwuiError;
use crate::resources::send_json;
use crate::transport::{encode_path_segment, validate_uuid, Transport, TransportRequest};

/// Client for the chats domain, bound to a transport + credential by
/// [`crate::OwuiClient::chats`].
#[derive(Clone)]
pub struct ChatsResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

#[allow(clippy::missing_errors_doc)]
impl ChatsResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    // --- List ---

    /// List chat summaries (no history payload, no query params).
    pub async fn list(&self) -> Result<Vec<ChatListEntry>, OwuiError> {
        self.list_page(None, None).await
    }

    /// List chat summaries with vendor `page` (1-indexed) and `limit` (<= 60)
    /// query parameters.
    pub async fn list_page(
        &self,
        page: Option<u32>,
        limit: Option<u32>,
    ) -> Result<Vec<ChatListEntry>, OwuiError> {
        self.list_with_params(page, limit, None, None, None, None, None)
            .await
    }

    /// Full-parameter chat listing (`page`, `limit`, `include_pinned`,
    /// `include_folders`, `sort_by`, `sort_dir`, `status`).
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
    ) -> Result<Vec<ChatListEntry>, OwuiError> {
        if page == Some(0) {
            return Err(OwuiError::InvalidInput("page must be >= 1".into()));
        }
        if let Some(limit) = limit {
            if !(1..=60).contains(&limit) {
                return Err(OwuiError::InvalidInput(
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

    // --- Pinned list ---

    /// The user's pinned, non-archived chats (`GET /api/v1/chats/pinned`).
    pub async fn list_pinned(&self) -> Result<Vec<ChatListEntry>, OwuiError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/chats/pinned", self.auth.clone()),
        )
        .await
    }

    // --- Create ---

    /// Create a chat from a [`ChatForm`] (`POST /api/v1/chats/new`).
    ///
    /// The chat `id` is SERVER-GENERATED — any id in the body is ignored.
    pub async fn create(&self, form: &ChatForm) -> Result<ChatDoc, OwuiError> {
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

    // --- Get ---

    /// Fetch a full chat document, DAG included.
    pub async fn get(&self, chat_id: &str) -> Result<ChatDoc, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    // --- Update (merge) ---

    /// Update a chat (`POST /api/v1/chats/{id}` — vendor merge-update).
    ///
    /// Body is [`ChatForm`]; the `chat` dict is merged top-level.
    pub async fn update(&self, chat_id: &str, form: &ChatForm) -> Result<ChatDoc, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), serde_json::to_value(form)?),
        )
        .await
    }

    // --- Delete ---

    /// Delete a chat (`DELETE /api/v1/chats/{id}`).
    pub async fn delete(&self, chat_id: &str) -> Result<bool, OwuiError> {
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

    // --- Pin status / toggle ---

    /// Is this chat pinned? (`GET /api/v1/chats/{id}/pinned`).
    pub async fn pinned_status(&self, chat_id: &str) -> Result<Option<bool>, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/pinned", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Toggle the chat pin (`POST /api/v1/chats/{id}/pin`).
    ///
    /// This is a TOGGLE — one POST both pins and unpins.
    pub async fn toggle_pin(&self, chat_id: &str) -> Result<ChatDoc, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/pin", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), serde_json::json!({})),
        )
        .await
    }

    // --- Children ---

    /// A chat's subagents, background processes, and scheduled timers
    /// (`GET /api/v1/chats/{id}/children`).
    pub async fn children(&self, chat_id: &str) -> Result<Vec<ChatChild>, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/children", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    // --- Folder move ---

    /// Move a chat into (or out of) a folder (`POST /api/v1/chats/{id}/folder`).
    pub async fn move_to_folder(
        &self,
        chat_id: &str,
        folder_id: Option<&str>,
    ) -> Result<ChatDoc, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/folder", encode_path_segment(chat_id));
        let body = serde_json::json!({ "folder_id": folder_id });
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    // --- Params ---

    /// Update a chat's generation params (`PATCH /api/v1/chats/{id}/params`).
    pub async fn update_params(
        &self,
        chat_id: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/params", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(crate::transport::HttpMethod::Patch, path, self.auth.clone())
                .with_body(crate::transport::TransportBody::Json(params)),
        )
        .await
    }

    // --- Tags ---

    /// Update a chat tag's color (`PATCH /api/v1/chats/{id}/tags`).
    pub async fn update_tags(
        &self,
        chat_id: &str,
        name: &str,
        color: &str,
    ) -> Result<Vec<serde_json::Value>, OwuiError> {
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
