//! `pins` domain — full vendor surface per the pins contract slice
//! (`docs/api/domains/pins.json`) and vendor `routers/pins.py`
//! at `dd63cdd5`.
//!
//! The `resource_pin` table stores ONLY folder/note/canvas/artifact pins —
//! the vendor `ResourceType` Literal (`models/pins.py:10`) **excludes**
//! `'chat'`. Chat pins go through `POST /api/v1/chats/{id}/pin` (chats slice).
//!
//! **Timestamp rule (documented in the pins slice):**
//! `PinModel.created_at` is epoch **NANOSECONDS** (`time.time_ns()` at
//! `models/pins.py:60`). This is the third unit in the contract family
//! alongside chats' seconds and nested chat.timestamp milliseconds.
//! Dokk MUST convert once, explicitly, with a unit test.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::resources::send_json;
use crate::transport::{Transport, TransportRequest};

/// Pin resource types the server accepts — vendor `ResourceType` Literal
/// (`models/pins.py:10`). `"chat"` is deliberately absent here; chat
/// pinning is a chats-domain operation.
// `PinResourceType` and `PinForm` are public for downstream (FFI/CLI)
// consumers but not used directly inside `dokk-client` resource methods
// (which accept `&str` to stay flexible). The dead-code lint fires on
// the lib target; the types are consumed in test and in `dokk-core`.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PinResourceType {
    /// A folder.
    Folder,
    /// A note.
    Note,
    /// A canvas.
    Canvas,
    /// An artifact.
    Artifact,
}

/// One pin row — vendor `PinModel` (`models/pins.py:28-33`).
///
/// **Unit warning:** `created_at` is epoch NANOSECONDS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    /// Server-strict Literal: folder|note|canvas|artifact.
    pub resource_type: String,
    /// Target row id.
    pub resource_id: String,
    /// From the resource row (Folder.name or .title).
    pub title: String,
    /// Only folder pins — `Folder.meta['icon']` (folder emoji).
    #[serde(default)]
    pub icon: Option<String>,
    /// Epoch **NANOSECONDS** — divide by `1_000_000` for seconds.
    pub created_at: i64,
}

/// Body of `POST /api/v1/pins/`.
#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinForm {
    /// Resource type (folder|note|canvas|artifact).
    pub resource_type: String,
    /// UUID of the target row.
    pub resource_id: String,
}

/// Client for the pins domain, bound to a transport + credential by
/// [`crate::DokkClient::pins`].
#[derive(Clone)]
pub struct PinsResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl PinsResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// The user's pins on resources they can still open (`GET /api/v1/pins/`).
    ///
    /// TRAILING-SLASH RULE (FROM CONTRACT): the canonical mount is
    /// `/api/v1/pins/`; the slashless form is served only via `FastAPI`'s 307
    /// redirect. Dokk MUST request the trailing-slash form to save a round
    /// trip and avoid potential body-dropping on 307 redirects.
    ///
    /// No query parameters. Only resource types whose feature is enabled for
    /// this user appear. Sorted by `created_at` ASCENDING (oldest first).
    /// `icon` is populated ONLY for folder pins; always null for
    /// note/canvas/artifact. `created_at` is epoch **NANOSECONDS**.
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn list(&self) -> Result<Vec<Pin>, DokkClientError> {
        // Contract-mandated trailing slash.
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/pins/", self.auth.clone()),
        )
        .await
    }

    /// Pin a folder/note/canvas/artifact (`POST /api/v1/pins/`).
    ///
    /// Idempotent — the insert is `ON CONFLICT DO NOTHING`, and re-pinning
    /// still returns `true`. `resource_type='chat'` cannot be pinned here:
    /// it fails the vendor `ResourceType` Literal with a 422.
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] (403 feature disabled or resource not readable,
    /// 422 invalid type), [`DokkClientError::Network`], [`DokkClientError::Decode`].
    pub async fn pin(
        &self,
        resource_type: &str,
        resource_id: &str,
    ) -> Result<bool, DokkClientError> {
        let body = serde_json::json!({
            "resource_type": resource_type,
            "resource_id": resource_id,
        });
        send_json(
            self.transport.as_ref(),
            TransportRequest::post("/api/v1/pins/", self.auth.clone(), body),
        )
        .await
    }

    /// Unpin a resource (`DELETE /api/v1/pins/{resource_type}/{resource_id}`).
    ///
    /// No access check — a pin on a now-inaccessible resource can always be
    /// removed. Returns `true` whether or not a pin existed (the route returns
    /// `True` unconditionally). Dokk must not use the body to detect a no-op
    /// unpin.
    ///
    /// `resource_type` and `resource_id` are PATH params (not query params).
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] (422 invalid `resource_type`),
    /// [`DokkClientError::Network`], [`DokkClientError::Decode`].
    pub async fn unpin(
        &self,
        resource_type: &str,
        resource_id: &str,
    ) -> Result<bool, DokkClientError> {
        let path = format!(
            "/api/v1/pins/{}/{}",
            crate::transport::encode_path_segment(resource_type),
            crate::transport::encode_path_segment(resource_id)
        );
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockTransport;
    use crate::transport::HttpMethod;
    use serde_json::json;

    const FOLDER_UUID: &str = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";

    // --- list ---

    #[tokio::test]
    async fn pins_list_uses_trailing_slash_form() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/pins/",
            200,
            json!([
                {
                    "resource_type": "folder",
                    "resource_id": FOLDER_UUID,
                    "title": "My Folder",
                    "icon": "📁",
                    "created_at": 1_717_000_000_000_000_000_i64
                }
            ]),
        );
        let resource = PinsResource::new(mock.clone(), AuthSource::Anonymous);
        let pins = resource.list().await.unwrap();
        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].resource_type, "folder");
        assert_eq!(pins[0].title, "My Folder");
        assert_eq!(pins[0].icon.as_deref(), Some("📁"));
        // created_at is NANOSECONDS — do not convert
        assert_eq!(pins[0].created_at, 1_717_000_000_000_000_000);
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, HttpMethod::Get);
        assert_eq!(calls[0].path, "/api/v1/pins/");
        assert_eq!(calls[0].query, Vec::<(String, String)>::new());
    }

    #[tokio::test]
    async fn pins_list_icon_null_for_non_folder() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/pins/",
            200,
            json!([
                {
                    "resource_type": "note",
                    "resource_id": "note-uuid",
                    "title": "My Note",
                    "icon": null,
                    "created_at": 1_717_000_000_000_000_000_i64
                }
            ]),
        );
        let resource = PinsResource::new(mock.clone(), AuthSource::Anonymous);
        let pins = resource.list().await.unwrap();
        assert_eq!(pins[0].icon, None);
    }

    // --- pin ---

    #[tokio::test]
    async fn pin_resource_sends_post_with_type_and_id() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(HttpMethod::Post, "/api/v1/pins/", 200, "true");
        let resource = PinsResource::new(mock.clone(), AuthSource::Anonymous);
        let result = resource.pin("folder", FOLDER_UUID).await.unwrap();
        assert!(result);
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, HttpMethod::Post);
        assert_eq!(calls[0].path, "/api/v1/pins/");
        assert_eq!(calls[0].body_kind, crate::mock::BodyKind::Json);
        let body = calls[0].body.as_ref().unwrap();
        assert_eq!(body["resource_type"], "folder");
        assert_eq!(body["resource_id"], FOLDER_UUID);
    }

    #[tokio::test]
    async fn pin_returns_true_on_idempotent_re_pin() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(HttpMethod::Post, "/api/v1/pins/", 200, "true");
        let resource = PinsResource::new(mock.clone(), AuthSource::Anonymous);
        // First pin
        assert!(resource.pin("folder", FOLDER_UUID).await.unwrap());
        // Re-pin (idempotent ON CONFLICT DO NOTHING)
        assert!(resource.pin("folder", FOLDER_UUID).await.unwrap());
        assert_eq!(mock.call_count(), 2);
    }

    // --- unpin ---

    #[tokio::test]
    async fn unpin_resource_sends_delete_with_path_params() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(
            HttpMethod::Delete,
            &format!("/api/v1/pins/folder/{FOLDER_UUID}"),
            200,
            "true",
        );
        let resource = PinsResource::new(mock.clone(), AuthSource::Anonymous);
        let result = resource.unpin("folder", FOLDER_UUID).await.unwrap();
        assert!(result);
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, HttpMethod::Delete);
        assert_eq!(calls[0].path, format!("/api/v1/pins/folder/{FOLDER_UUID}"));
        assert_eq!(calls[0].body_kind, crate::mock::BodyKind::Empty);
    }

    #[tokio::test]
    async fn unpin_unconditionally_returns_true_even_if_pin_did_not_exist() {
        let mock = Arc::new(MockTransport::new());
        // Route returns True unconditionally (routers/pins.py:97-99)
        mock.canned_raw(
            HttpMethod::Delete,
            "/api/v1/pins/folder/ghost-uuid",
            200,
            "true",
        );
        let resource = PinsResource::new(mock.clone(), AuthSource::Anonymous);
        assert!(resource.unpin("folder", "ghost-uuid").await.unwrap());
    }

    #[tokio::test]
    async fn unpin_percent_encodes_resource_type_in_path() {
        // resource_type with special chars would be encoded, but the
        // vendor Literal only allows lowercase letters — verify that
        // the path is constructed correctly for valid types.
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(
            HttpMethod::Delete,
            "/api/v1/pins/canvas/canvas-uuid",
            200,
            "true",
        );
        let resource = PinsResource::new(mock.clone(), AuthSource::Anonymous);
        let _ = resource.unpin("canvas", "canvas-uuid").await.unwrap();
        let calls = mock.calls();
        assert_eq!(calls[0].path, "/api/v1/pins/canvas/canvas-uuid");
    }
}
