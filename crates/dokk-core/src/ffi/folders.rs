//! `folders` domain FFI surface.

use super::{DokkController, DokkError, DokkFolder};

#[uniffi::export]
impl DokkController {
    /// `GET /api/v1/folders/` — flat list; client rebuilds the tree.
    ///
    /// # Errors
    ///
    /// See [`DokkError`].
    pub async fn list_folders(&self) -> Result<Vec<DokkFolder>, DokkError> {
        let rows = self
            .dispatch(|client| async move { client.folders().list().await })
            .await?;
        Ok(rows
            .iter()
            .map(|e| DokkFolder {
                id: e.id.clone(),
                name: e.name.clone(),
                parent_id: e.parent_id.clone(),
                is_expanded: e.is_expanded,
                created_at_unix_s: e.created_at,
                updated_at_unix_s: e.updated_at,
            })
            .collect())
    }

    /// `POST /api/v1/folders/` — create a folder.
    ///
    /// # Errors
    ///
    /// See [`DokkError`]: `Auth` (403 feature/permission), `Server` (400
    /// duplicate name or missing parent owner).
    pub async fn create_folder(
        &self,
        name: String,
        parent_id: Option<String>,
    ) -> Result<DokkFolder, DokkError> {
        let f = self
            .dispatch(move |client| async move {
                client
                    .folders()
                    .create(&name, None, None, parent_id.as_deref())
                    .await
            })
            .await?;
        Ok(DokkFolder {
            id: f.id,
            name: f.name,
            parent_id: f.parent_id,
            is_expanded: f.is_expanded,
            created_at_unix_s: f.created_at,
            updated_at_unix_s: f.updated_at,
        })
    }

    /// `DELETE /api/v1/folders/{id}` — delete a folder.
    ///
    /// # Errors
    ///
    /// See [`DokkError`]: `Auth` (403 non-owner), `Server` (400/404).
    pub async fn delete_folder(
        &self,
        folder_id: String,
        delete_contents: Option<bool>,
    ) -> Result<bool, DokkError> {
        self.dispatch(move |client| async move {
            client.folders().delete(&folder_id, delete_contents).await
        })
        .await
    }

    /// `POST /api/v1/folders/{id}/update` — rename a folder.
    ///
    /// # Errors
    ///
    /// See [`DokkError`]: `Auth` (403/404), `Server` (400 duplicate name).
    pub async fn rename_folder(
        &self,
        folder_id: String,
        name: String,
    ) -> Result<DokkFolder, DokkError> {
        let f = self
            .dispatch(move |client| async move {
                client
                    .folders()
                    .update(&folder_id, Some(&name), None, None)
                    .await
            })
            .await?;
        Ok(DokkFolder {
            id: f.id,
            name: f.name,
            parent_id: f.parent_id,
            is_expanded: f.is_expanded,
            created_at_unix_s: f.created_at,
            updated_at_unix_s: f.updated_at,
        })
    }

    /// `POST /api/v1/folders/{id}/update/parent` — re-parent a folder.
    ///
    /// # Errors
    ///
    /// See [`DokkError`]: `Auth` (403/404), `Server` (400 cycle/duplicate).
    pub async fn move_folder(
        &self,
        folder_id: String,
        parent_id: Option<String>,
    ) -> Result<DokkFolder, DokkError> {
        let f = self
            .dispatch(move |client| async move {
                client
                    .folders()
                    .update_parent(&folder_id, parent_id.as_deref())
                    .await
            })
            .await?;
        Ok(DokkFolder {
            id: f.id,
            name: f.name,
            parent_id: f.parent_id,
            is_expanded: f.is_expanded,
            created_at_unix_s: f.created_at,
            updated_at_unix_s: f.updated_at,
        })
    }

    /// `POST /api/v1/folders/{id}/update/expanded` — set sidebar expand state.
    ///
    /// # Errors
    ///
    /// See [`DokkError`].
    pub async fn set_folder_expanded(
        &self,
        folder_id: String,
        is_expanded: bool,
    ) -> Result<DokkFolder, DokkError> {
        let f = self
            .dispatch(move |client| async move {
                client
                    .folders()
                    .update_expanded(&folder_id, is_expanded)
                    .await
            })
            .await?;
        Ok(DokkFolder {
            id: f.id,
            name: f.name,
            parent_id: f.parent_id,
            is_expanded: f.is_expanded,
            created_at_unix_s: f.created_at,
            updated_at_unix_s: f.updated_at,
        })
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
    const PARENT_UUID: &str = "bbbbbbbb-cccc-4ddd-8eee-ffffffffffff";

    fn folder_list_json() -> serde_json::Value {
        json!([{
            "id": FOLDER_UUID,
            "user_id": "u1",
            "name": "My Folder",
            "parent_id": null,
            "is_expanded": true,
            "unread_count": 0,
            "write_access": true,
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_001_000_i64
        }])
    }

    fn folder_json() -> serde_json::Value {
        json!({
            "id": FOLDER_UUID,
            "user_id": "u1",
            "name": "My Folder",
            "parent_id": null,
            "is_expanded": false,
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_001_000_i64
        })
    }

    #[tokio::test]
    async fn list_folders_maps_records() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(HttpMethod::Get, "/api/v1/folders/", 200, folder_list_json());
        let c = api_key_controller(mock);
        let folders = c.list_folders().await.unwrap();
        assert_eq!(
            folders,
            vec![DokkFolder {
                id: FOLDER_UUID.into(),
                name: "My Folder".into(),
                parent_id: None,
                is_expanded: true,
                created_at_unix_s: 1_717_000_000,
                updated_at_unix_s: 1_717_001_000,
            }]
        );
    }

    #[tokio::test]
    async fn create_folder_maps_record() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(HttpMethod::Post, "/api/v1/folders/", 200, folder_json());
        let c = api_key_controller(mock);
        let f = c.create_folder("My Folder".into(), None).await.unwrap();
        assert_eq!(f.id, FOLDER_UUID);
        assert_eq!(f.name, "My Folder");
        assert!(!f.is_expanded);
    }

    #[tokio::test]
    async fn create_folder_with_parent_sends_parent_id() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            "/api/v1/folders/",
            200,
            json!({
                "id": FOLDER_UUID, "user_id": "u1", "name": "Child",
                "parent_id": PARENT_UUID, "is_expanded": false,
                "created_at": 1_717_000_000_i64, "updated_at": 1_717_000_000_i64
            }),
        );
        let c = api_key_controller(mock.clone());
        let f = c
            .create_folder("Child".into(), Some(PARENT_UUID.into()))
            .await
            .unwrap();
        assert_eq!(f.parent_id.as_deref(), Some(PARENT_UUID));
        let calls = mock.calls();
        assert_eq!(calls[0].body.as_ref().unwrap()["parent_id"], PARENT_UUID);
    }

    #[tokio::test]
    async fn delete_folder_returns_bool() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(
            HttpMethod::Delete,
            &format!("/api/v1/folders/{FOLDER_UUID}"),
            200,
            "true",
        );
        let c = api_key_controller(mock);
        assert!(c.delete_folder(FOLDER_UUID.into(), None).await.unwrap());
    }

    #[tokio::test]
    async fn rename_folder_maps_record() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            &format!("/api/v1/folders/{FOLDER_UUID}/update"),
            200,
            folder_json(),
        );
        let c = api_key_controller(mock.clone());
        let f = c
            .rename_folder(FOLDER_UUID.into(), "My Folder".into())
            .await
            .unwrap();
        assert_eq!(f.name, "My Folder");
        let calls = mock.calls();
        assert_eq!(calls[0].body.as_ref().unwrap()["name"], "My Folder");
    }

    #[tokio::test]
    async fn move_folder_sends_parent_id() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            &format!("/api/v1/folders/{FOLDER_UUID}/update/parent"),
            200,
            json!({
                "id": FOLDER_UUID, "user_id": "u1", "name": "My Folder",
                "parent_id": PARENT_UUID, "is_expanded": false,
                "created_at": 1_717_000_000_i64, "updated_at": 1_717_001_000_i64
            }),
        );
        let c = api_key_controller(mock.clone());
        let f = c
            .move_folder(FOLDER_UUID.into(), Some(PARENT_UUID.into()))
            .await
            .unwrap();
        assert_eq!(f.parent_id.as_deref(), Some(PARENT_UUID));
        let calls = mock.calls();
        assert_eq!(calls[0].body.as_ref().unwrap()["parent_id"], PARENT_UUID);
    }

    #[tokio::test]
    async fn set_folder_expanded_sends_flag() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            &format!("/api/v1/folders/{FOLDER_UUID}/update/expanded"),
            200,
            json!({
                "id": FOLDER_UUID, "user_id": "u1", "name": "My Folder",
                "parent_id": null, "is_expanded": true,
                "created_at": 1_717_000_000_i64, "updated_at": 1_717_001_000_i64
            }),
        );
        let c = api_key_controller(mock.clone());
        let f = c
            .set_folder_expanded(FOLDER_UUID.into(), true)
            .await
            .unwrap();
        assert!(f.is_expanded);
        let calls = mock.calls();
        assert_eq!(calls[0].body.as_ref().unwrap()["is_expanded"], true);
    }
}
