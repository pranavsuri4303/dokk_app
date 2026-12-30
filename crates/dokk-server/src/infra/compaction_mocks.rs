//! In-memory mock store for [`CompactionStore`].
#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{CompactionRecord, CompactionStore};

#[derive(Debug, Default)]
pub struct MockCompactionStore {
    records: Mutex<HashMap<Uuid, CompactionRecord>>,
}

#[async_trait]
impl CompactionStore for MockCompactionStore {
    async fn create(&self, record: CompactionRecord) -> Result<CompactionRecord, ServerError> {
        self.records
            .lock()
            .unwrap()
            .insert(record.id, record.clone());
        Ok(record)
    }

    async fn list(&self, session_id: Uuid) -> Result<Vec<CompactionRecord>, ServerError> {
        let mut records: Vec<_> = self
            .records
            .lock()
            .unwrap()
            .values()
            .filter(|r| r.session_id == session_id)
            .cloned()
            .collect();
        records.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));
        Ok(records)
    }

    async fn get(&self, id: Uuid) -> Result<Option<CompactionRecord>, ServerError> {
        Ok(self.records.lock().unwrap().get(&id).cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Duration, Utc};

    fn record(session_id: Uuid, created_at: DateTime<Utc>) -> CompactionRecord {
        CompactionRecord {
            id: Uuid::now_v7(),
            session_id,
            range_start: None,
            summary: "placeholder".into(),
            model: None,
            token_count: Some(1),
            created_at,
        }
    }

    #[tokio::test]
    async fn mock_compaction_create_get_roundtrip() {
        let store = MockCompactionStore::default();
        let session = Uuid::now_v7();
        let rec = record(session, Utc::now());

        let created = store.create(rec.clone()).await.unwrap();
        assert_eq!(created, rec);
        let found = store.get(rec.id).await.unwrap().unwrap();
        assert_eq!(found, rec);
        assert!(store.get(Uuid::now_v7()).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn mock_compaction_list_filters_session_and_orders_newest_first() {
        let store = MockCompactionStore::default();
        let a = Uuid::now_v7();
        let b = Uuid::now_v7();
        let base = Utc::now();

        let older = record(a, base - Duration::seconds(60));
        let newer = record(a, base - Duration::seconds(30));
        let other = record(b, base - Duration::seconds(10));
        for rec in [&older, &newer, &other] {
            store.create(rec.clone()).await.unwrap();
        }

        let listed = store.list(a).await.unwrap();
        assert_eq!(
            listed.iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![newer.id, older.id]
        );
        let other_list = store.list(b).await.unwrap();
        assert_eq!(
            other_list.iter().map(|r| r.id).collect::<Vec<_>>(),
            vec![other.id]
        );
        assert!(store.list(Uuid::now_v7()).await.unwrap().is_empty());
    }
}
