#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{PinRecord, PinStore};

#[derive(Debug, Default)]
pub struct MockPinStore {
    pins: Mutex<HashMap<Uuid, PinRecord>>,
}

impl MockPinStore {
    #[allow(clippy::missing_panics_doc)]
    pub fn insert(&self, record: PinRecord) {
        self.pins.lock().unwrap().insert(record.id, record);
    }
}

#[async_trait]
impl PinStore for MockPinStore {
    async fn list_pins(
        &self,
        user_id: Uuid,
        resource_type: Option<&str>,
    ) -> Result<Vec<PinRecord>, ServerError> {
        let mut list: Vec<_> = self
            .pins
            .lock()
            .unwrap()
            .values()
            .filter(|p| {
                p.user_id == user_id && resource_type.is_none_or(|rt| p.resource_type == rt)
            })
            .cloned()
            .collect();
        list.sort_by_key(|p| p.pinned_at);
        Ok(list)
    }

    async fn create_pin(
        &self,
        user_id: Uuid,
        resource_type: &str,
        resource_id: Uuid,
    ) -> Result<PinRecord, ServerError> {
        let mut map = self.pins.lock().unwrap();
        let existing = map.values().find(|p| {
            p.user_id == user_id && p.resource_type == resource_type && p.resource_id == resource_id
        });
        if let Some(pin) = existing {
            return Ok(pin.clone());
        }
        let record = PinRecord {
            id: Uuid::now_v7(),
            user_id,
            resource_type: resource_type.to_string(),
            resource_id,
            ordinal: 0,
            pinned_at: Utc::now(),
        };
        map.insert(record.id, record.clone());
        Ok(record)
    }

    async fn delete_pin(
        &self,
        user_id: Uuid,
        resource_type: &str,
        resource_id: Uuid,
    ) -> Result<bool, ServerError> {
        let mut map = self.pins.lock().unwrap();
        let key = map.iter().find_map(|(k, p)| {
            if p.user_id == user_id
                && p.resource_type == resource_type
                && p.resource_id == resource_id
            {
                Some(*k)
            } else {
                None
            }
        });
        Ok(key.is_some_and(|k| map.remove(&k).is_some()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mock_pin_create_list_delete() {
        let store = MockPinStore::default();
        let uid = Uuid::now_v7();
        let rid = Uuid::now_v7();

        let created = store.create_pin(uid, "folder", rid).await.unwrap();
        assert_eq!(created.resource_type, "folder");
        assert_eq!(created.resource_id, rid);

        let list = store.list_pins(uid, None).await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].resource_type, "folder");

        let deleted = store.delete_pin(uid, "folder", rid).await.unwrap();
        assert!(deleted);

        let list = store.list_pins(uid, None).await.unwrap();
        assert_eq!(list.as_slice(), [] as [PinRecord; 0]);
    }

    #[tokio::test]
    async fn mock_pin_cross_user_ownership() {
        let store = MockPinStore::default();
        let u1 = Uuid::now_v7();
        let u2 = Uuid::now_v7();
        let rid = Uuid::now_v7();

        store.create_pin(u1, "folder", rid).await.unwrap();

        assert_eq!(
            store.list_pins(u2, None).await.unwrap().as_slice(),
            [] as [PinRecord; 0]
        );
        assert!(!store.delete_pin(u2, "folder", rid).await.unwrap());
    }

    #[tokio::test]
    async fn mock_pin_timestamp_is_datetime_not_ns() {
        let store = MockPinStore::default();
        let uid = Uuid::now_v7();
        let created = store
            .create_pin(uid, "folder", Uuid::now_v7())
            .await
            .unwrap();
        let now = Utc::now();
        let diff = now.signed_duration_since(created.pinned_at);
        assert!(diff.num_seconds().unsigned_abs() < 5);
    }

    #[tokio::test]
    async fn mock_pin_filter_by_resource_type() {
        let store = MockPinStore::default();
        let uid = Uuid::now_v7();
        store
            .create_pin(uid, "folder", Uuid::now_v7())
            .await
            .unwrap();
        store.create_pin(uid, "note", Uuid::now_v7()).await.unwrap();

        let folders = store.list_pins(uid, Some("folder")).await.unwrap();
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].resource_type, "folder");

        let all = store.list_pins(uid, None).await.unwrap();
        assert_eq!(all.len(), 2);
    }
}
