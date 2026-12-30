//! `pins` domain FFI surface.
//!
//! **Timestamp rule:** wire `created_at` is epoch NANOSECONDS
//! (`models/pins.py:33,60`). The FFI record stores Unix **seconds**
//! (`created_at_unix_s`). The conversion — `ns / 1_000_000_000` — happens
//! exactly once in this file and is verified by a dedicated unit test.

use super::{DokkController, DokkError, DokkPin};

/// ns → s divisor: 1 second = 1,000,000,000 nanoseconds.
const NS_PER_S: i64 = 1_000_000_000;

#[uniffi::export]
impl DokkController {
    /// `GET /api/v1/pins/` — resource pins for the authenticated user.
    ///
    /// # Errors
    ///
    /// See [`DokkError`].
    pub async fn list_pins(&self) -> Result<Vec<DokkPin>, DokkError> {
        let pins = self
            .dispatch(|client| async move { client.pins().list().await })
            .await?;
        Ok(pins
            .iter()
            .map(|p| DokkPin {
                resource_type: p.resource_type.clone(),
                resource_id: p.resource_id.clone(),
                title: p.title.clone(),
                icon: p.icon.clone(),
                // Wire created_at is epoch NANOSECONDS (models/pins.py:33,60).
                // Divide by 1_000_000_000 to convert to Unix seconds.
                created_at_unix_s: p.created_at / NS_PER_S,
            })
            .collect())
    }

    /// `POST /api/v1/pins/` — pin a resource.
    ///
    /// `resource_type` must be one of `folder|note|canvas|artifact`.
    /// Chat pinning goes through `POST /api/v1/chats/{id}/pin` (chats domain).
    ///
    /// # Errors
    ///
    /// See [`DokkError`]: `Auth` (403 feature disabled or unreadable), `Server`
    /// (422 invalid `resource_type`).
    pub async fn pin_resource(
        &self,
        resource_type: String,
        resource_id: String,
    ) -> Result<bool, DokkError> {
        self.dispatch(
            move |client| async move { client.pins().pin(&resource_type, &resource_id).await },
        )
        .await
    }

    /// `DELETE /api/v1/pins/{resource_type}/{resource_id}` — unpin a resource.
    ///
    /// # Errors
    ///
    /// See [`DokkError`]: `Server` (422 invalid `resource_type`).
    pub async fn unpin_resource(
        &self,
        resource_type: String,
        resource_id: String,
    ) -> Result<bool, DokkError> {
        self.dispatch(move |client| async move {
            client.pins().unpin(&resource_type, &resource_id).await
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::test_support::api_key_controller;
    use dokk_client::{HttpMethod, MockTransport};
    use serde_json::json;
    use std::sync::Arc;

    const FOLDER_UUID: &str = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";

    #[test]
    fn ns_to_s_conversion_is_exact() {
        // 1_717_000_000 seconds expressed in nanoseconds.
        let ns: i64 = 1_717_000_000_000_000_000;
        let want_s: i64 = 1_717_000_000;
        assert_eq!(ns / NS_PER_S, want_s);
        // Edge: a small positive value less than 1 second.
        assert_eq!(999_999_999_i64 / NS_PER_S, 0);
        // Truncation: sub-second precision is floored toward zero.
        let ns_partial: i64 = 1_717_000_000_999_999_999;
        assert_eq!(ns_partial / NS_PER_S, want_s);
    }

    #[tokio::test]
    async fn list_pins_maps_records_and_converts_ns_to_s() {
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
                },
                {
                    "resource_type": "note",
                    "resource_id": "note-uuid",
                    "title": "My Note",
                    "icon": null,
                    "created_at": 1_717_000_001_000_000_000_i64
                }
            ]),
        );
        let c = api_key_controller(mock);
        let pins = c.list_pins().await.unwrap();
        assert_eq!(pins.len(), 2);
        assert_eq!(
            pins[0],
            DokkPin {
                resource_type: "folder".into(),
                resource_id: FOLDER_UUID.into(),
                title: "My Folder".into(),
                icon: Some("📁".into()),
                created_at_unix_s: 1_717_000_000,
            }
        );
        assert_eq!(
            pins[1],
            DokkPin {
                resource_type: "note".into(),
                resource_id: "note-uuid".into(),
                title: "My Note".into(),
                icon: None,
                created_at_unix_s: 1_717_000_001,
            }
        );
    }

    #[tokio::test]
    async fn pin_resource_returns_true_and_sends_body() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(HttpMethod::Post, "/api/v1/pins/", 200, "true");
        let c = api_key_controller(mock.clone());
        assert!(c
            .pin_resource("folder".into(), FOLDER_UUID.into())
            .await
            .unwrap());
        let calls = mock.calls();
        assert_eq!(calls[0].method, HttpMethod::Post);
        assert_eq!(calls[0].path, "/api/v1/pins/");
        assert_eq!(calls[0].body.as_ref().unwrap()["resource_type"], "folder");
        assert_eq!(calls[0].body.as_ref().unwrap()["resource_id"], FOLDER_UUID);
    }

    #[tokio::test]
    async fn unpin_resource_sends_delete_with_path_params() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(
            HttpMethod::Delete,
            &format!("/api/v1/pins/folder/{FOLDER_UUID}"),
            200,
            "true",
        );
        let c = api_key_controller(mock.clone());
        assert!(c
            .unpin_resource("folder".into(), FOLDER_UUID.into())
            .await
            .unwrap());
        let calls = mock.calls();
        assert_eq!(calls[0].method, HttpMethod::Delete);
        assert_eq!(calls[0].path, format!("/api/v1/pins/folder/{FOLDER_UUID}"));
    }
}
