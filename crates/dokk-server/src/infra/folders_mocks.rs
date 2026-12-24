#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{FolderRecord, FolderStore};

#[derive(Debug, Default)]
pub struct MockFolderStore {
    folders: Mutex<HashMap<Uuid, FolderRecord>>,
}

impl MockFolderStore {
    #[allow(clippy::missing_panics_doc)]
    pub fn insert(&self, record: FolderRecord) {
        self.folders.lock().unwrap().insert(record.id, record);
    }
}

#[async_trait]
impl FolderStore for MockFolderStore {
    async fn get_folder(&self, id: Uuid) -> Result<Option<FolderRecord>, ServerError> {
        Ok(self.folders.lock().unwrap().get(&id).cloned())
    }

    async fn get_folder_owned(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<FolderRecord>, ServerError> {
        Ok(self
            .folders
            .lock()
            .unwrap()
            .get(&id)
            .filter(|f| f.user_id == user_id)
            .cloned())
    }

    async fn list_folders(&self, user_id: Uuid) -> Result<Vec<FolderRecord>, ServerError> {
        let mut list: Vec<_> = self
            .folders
            .lock()
            .unwrap()
            .values()
            .filter(|f| f.user_id == user_id)
            .cloned()
            .collect();
        list.sort_by_key(|f| f.created_at);
        Ok(list)
    }

    async fn create_folder(&self, record: FolderRecord) -> Result<FolderRecord, ServerError> {
        self.folders
            .lock()
            .unwrap()
            .insert(record.id, record.clone());
        Ok(record)
    }

    async fn update_folder(
        &self,
        id: Uuid,
        user_id: Uuid,
        name: Option<String>,
    ) -> Result<FolderRecord, ServerError> {
        let mut map = self.folders.lock().unwrap();
        let folder = map
            .get_mut(&id)
            .filter(|f| f.user_id == user_id)
            .ok_or_else(|| ServerError::NotFound("folder not found".into()))?;
        if let Some(n) = name {
            folder.name = n;
        }
        folder.updated_at = Utc::now();
        Ok(folder.clone())
    }

    async fn update_folder_parent(
        &self,
        id: Uuid,
        user_id: Uuid,
        parent_id: Option<Uuid>,
    ) -> Result<FolderRecord, ServerError> {
        let mut map = self.folders.lock().unwrap();
        let folder = map
            .get_mut(&id)
            .filter(|f| f.user_id == user_id)
            .ok_or_else(|| ServerError::NotFound("folder not found".into()))?;
        folder.parent_id = parent_id;
        folder.updated_at = Utc::now();
        Ok(folder.clone())
    }

    async fn update_folder_expanded(
        &self,
        id: Uuid,
        user_id: Uuid,
        is_expanded: bool,
    ) -> Result<FolderRecord, ServerError> {
        let mut map = self.folders.lock().unwrap();
        let folder = map
            .get_mut(&id)
            .filter(|f| f.user_id == user_id)
            .ok_or_else(|| ServerError::NotFound("folder not found".into()))?;
        folder.is_expanded = is_expanded;
        folder.updated_at = Utc::now();
        Ok(folder.clone())
    }

    async fn delete_folder(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        let mut map = self.folders.lock().unwrap();
        if map.get(&id).is_none_or(|f| f.user_id != user_id) {
            return Ok(false);
        }
        Ok(map.remove(&id).is_some())
    }

    async fn check_name_unique(
        &self,
        user_id: Uuid,
        parent_id: Option<Uuid>,
        name: &str,
        exclude_id: Option<Uuid>,
    ) -> Result<bool, ServerError> {
        let name_lower = name.to_lowercase();
        let unique = !self.folders.lock().unwrap().values().any(|f| {
            f.user_id == user_id
                && f.parent_id == parent_id
                && f.name.to_lowercase() == name_lower
                && exclude_id.is_none_or(|eid| f.id != eid)
        });
        Ok(unique)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mock_folder_crud() {
        let store = MockFolderStore::default();
        let uid = Uuid::now_v7();
        let fid = Uuid::now_v7();
        let created = store
            .create_folder(FolderRecord {
                id: fid,
                user_id: uid,
                parent_id: None,
                name: "Test".into(),
                is_expanded: true,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .await
            .unwrap();
        assert_eq!(created.name, "Test");

        let found = store.get_folder(fid).await.unwrap().unwrap();
        assert_eq!(found.name, "Test");

        let updated = store
            .update_folder(fid, uid, Some("Renamed".into()))
            .await
            .unwrap();
        assert_eq!(updated.name, "Renamed");

        let list = store.list_folders(uid).await.unwrap();
        assert_eq!(list.len(), 1);

        store.delete_folder(fid, uid).await.unwrap();
        assert!(store.get_folder(fid).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn mock_folder_ownership_enforced() {
        let store = MockFolderStore::default();
        let u1 = Uuid::now_v7();
        let u2 = Uuid::now_v7();
        let fid = Uuid::now_v7();
        store
            .create_folder(FolderRecord {
                id: fid,
                user_id: u1,
                parent_id: None,
                name: "Mine".into(),
                is_expanded: true,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .await
            .unwrap();

        assert!(store.get_folder_owned(fid, u2).await.unwrap().is_none());
        assert!(store
            .update_folder(fid, u2, Some("Nope".into()))
            .await
            .is_err());
        assert!(!store.delete_folder(fid, u2).await.unwrap());
    }

    #[tokio::test]
    async fn mock_folder_name_unique_enforced() {
        let store = MockFolderStore::default();
        let uid = Uuid::now_v7();
        store
            .create_folder(FolderRecord {
                id: Uuid::now_v7(),
                user_id: uid,
                parent_id: None,
                name: "Work".into(),
                is_expanded: true,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .await
            .unwrap();
        assert!(!store
            .check_name_unique(uid, None, "work", None)
            .await
            .unwrap());
        assert!(store
            .check_name_unique(uid, None, "Personal", None)
            .await
            .unwrap());
    }

    #[tokio::test]
    async fn mock_folder_missing_returns_none() {
        let store = MockFolderStore::default();
        assert!(store.get_folder(Uuid::now_v7()).await.unwrap().is_none());
    }
}
