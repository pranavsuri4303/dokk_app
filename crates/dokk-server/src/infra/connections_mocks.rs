#![allow(missing_docs)]
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{ConnectionRecord, ConnectionStore};

#[derive(Debug, Default)]
pub struct MockConnectionStore {
    connections: Mutex<HashMap<Uuid, ConnectionRecord>>,
}

impl MockConnectionStore {
    #[allow(clippy::missing_panics_doc)]
    pub fn insert(&self, record: ConnectionRecord) {
        self.connections.lock().unwrap().insert(record.id, record);
    }
}

#[async_trait]
impl ConnectionStore for MockConnectionStore {
    async fn get_connection(&self, id: Uuid) -> Result<Option<ConnectionRecord>, ServerError> {
        Ok(self.connections.lock().unwrap().get(&id).cloned())
    }

    async fn get_connection_owned(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<ConnectionRecord>, ServerError> {
        Ok(self
            .connections
            .lock()
            .unwrap()
            .get(&id)
            .filter(|c| c.user_id == user_id)
            .cloned())
    }

    async fn list_connections(&self, user_id: Uuid) -> Result<Vec<ConnectionRecord>, ServerError> {
        let mut list: Vec<_> = self
            .connections
            .lock()
            .unwrap()
            .values()
            .filter(|c| c.user_id == user_id)
            .cloned()
            .collect();
        list.sort_by_key(|c| c.created_at);
        Ok(list)
    }

    async fn create_connection(
        &self,
        record: ConnectionRecord,
    ) -> Result<ConnectionRecord, ServerError> {
        self.connections
            .lock()
            .unwrap()
            .insert(record.id, record.clone());
        Ok(record)
    }

    async fn update_connection(
        &self,
        record: ConnectionRecord,
    ) -> Result<ConnectionRecord, ServerError> {
        let mut map = self.connections.lock().unwrap();
        let existing = map
            .get_mut(&record.id)
            .filter(|c| c.user_id == record.user_id)
            .ok_or_else(|| ServerError::NotFound("connection not found".into()))?;
        *existing = record.clone();
        Ok(record)
    }

    async fn delete_connection(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        let mut map = self.connections.lock().unwrap();
        if map.get(&id).is_none_or(|c| c.user_id != user_id) {
            return Ok(false);
        }
        Ok(map.remove(&id).is_some())
    }

    async fn check_connection_unique(
        &self,
        user_id: Uuid,
        kind: &str,
        url: &str,
        exclude_id: Option<Uuid>,
    ) -> Result<bool, ServerError> {
        let unique = !self.connections.lock().unwrap().values().any(|c| {
            c.user_id == user_id
                && c.kind == kind
                && c.url == url
                && exclude_id.is_none_or(|eid| c.id != eid)
        });
        Ok(unique)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::assert_is_empty)]
    use super::*;
    use chrono::Utc;

    fn rec(uid: Uuid, kind: &str, url: &str) -> ConnectionRecord {
        let now = Utc::now();
        ConnectionRecord {
            id: Uuid::now_v7(),
            user_id: uid,
            kind: kind.into(),
            url: url.into(),
            key_hash: None,
            key_ciphertext: None,
            key_hint: None,
            config: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[tokio::test]
    async fn mock_connection_crud_roundtrip() {
        let store = MockConnectionStore::default();
        let uid = Uuid::now_v7();
        let created = store
            .create_connection(rec(uid, "openai", "https://api.openai.com/v1"))
            .await
            .unwrap();
        assert_eq!(created.kind, "openai");

        let found = store.get_connection(created.id).await.unwrap().unwrap();
        assert_eq!(found.url, "https://api.openai.com/v1");

        let list = store.list_connections(uid).await.unwrap();
        assert_eq!(list.len(), 1);

        let mut updated = found;
        updated.url = "https://example.test/v1".into();
        updated.key_hash = Some("abc".into());
        let saved = store.update_connection(updated).await.unwrap();
        assert_eq!(saved.url, "https://example.test/v1");
        assert_eq!(saved.key_hash.as_deref(), Some("abc"));

        assert!(store.delete_connection(created.id, uid).await.unwrap());
        assert!(store.get_connection(created.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn mock_connection_missing_returns_none() {
        let store = MockConnectionStore::default();
        assert!(store
            .get_connection(Uuid::now_v7())
            .await
            .unwrap()
            .is_none());
        assert!(!store
            .delete_connection(Uuid::now_v7(), Uuid::now_v7())
            .await
            .unwrap());
    }

    #[tokio::test]
    async fn mock_connection_ownership_enforced() {
        let store = MockConnectionStore::default();
        let u1 = Uuid::now_v7();
        let u2 = Uuid::now_v7();
        let created = store
            .create_connection(rec(u1, "ollama", "http://localhost:11434"))
            .await
            .unwrap();

        assert!(store
            .get_connection_owned(created.id, u2)
            .await
            .unwrap()
            .is_none());
        let mut forged = created.clone();
        forged.user_id = u2;
        assert!(store.update_connection(forged).await.is_err());
        assert!(!store.delete_connection(created.id, u2).await.unwrap());
        assert!(store.list_connections(u2).await.unwrap().is_empty());
        assert_eq!(store.list_connections(u1).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn mock_connection_uniqueness_enforced() {
        let store = MockConnectionStore::default();
        let uid = Uuid::now_v7();
        let created = store
            .create_connection(rec(uid, "openai", "https://api.openai.com/v1"))
            .await
            .unwrap();
        assert!(!store
            .check_connection_unique(uid, "openai", "https://api.openai.com/v1", None)
            .await
            .unwrap());
        // Excluding the row itself keeps an update to the same URL unique.
        assert!(store
            .check_connection_unique(uid, "openai", "https://api.openai.com/v1", Some(created.id))
            .await
            .unwrap());
        assert!(store
            .check_connection_unique(uid, "ollama", "https://api.openai.com/v1", None)
            .await
            .unwrap());
        let other = Uuid::now_v7();
        assert!(store
            .check_connection_unique(other, "openai", "https://api.openai.com/v1", None)
            .await
            .unwrap());
    }

    #[tokio::test]
    async fn mock_connection_list_oldest_first() {
        let store = MockConnectionStore::default();
        let uid = Uuid::now_v7();
        let mut older = rec(uid, "openai", "https://older.example");
        older.created_at = Utc::now() - chrono::Duration::seconds(60);
        let newer = rec(uid, "openai", "https://newer.example");
        store.create_connection(newer).await.unwrap();
        store.create_connection(older.clone()).await.unwrap();
        let list = store.list_connections(uid).await.unwrap();
        assert_eq!(list[0].id, older.id);
    }
}
