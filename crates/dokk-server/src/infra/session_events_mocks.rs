#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{EventLogStore, SessionEventRecord};

#[derive(Debug, Default)]
pub struct MockEventLogStore {
    events: Mutex<HashMap<Uuid, Vec<SessionEventRecord>>>,
}

#[async_trait]
impl EventLogStore for MockEventLogStore {
    async fn append_event(
        &self,
        session_id: Uuid,
        kind: &str,
        payload: serde_json::Value,
    ) -> Result<SessionEventRecord, ServerError> {
        let mut sessions = self.events.lock().unwrap();
        let list = sessions.entry(session_id).or_default();
        let seq = list.iter().map(|e| e.seq).max().map_or(0, |max| max + 1);
        let record = SessionEventRecord {
            id: Uuid::now_v7(),
            session_id,
            seq,
            kind: kind.to_owned(),
            payload,
            created_at: Utc::now(),
        };
        list.push(record.clone());
        Ok(record)
    }

    async fn list_events(
        &self,
        session_id: Uuid,
        after_seq: Option<i64>,
    ) -> Result<Vec<SessionEventRecord>, ServerError> {
        let sessions = self.events.lock().unwrap();
        let mut events = sessions.get(&session_id).cloned().unwrap_or_default();
        events.sort_by_key(|e| e.seq);
        if let Some(after) = after_seq {
            events.retain(|e| e.seq > after);
        }
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn mock_event_log_append_assigns_monotonic_seq() {
        let store = MockEventLogStore::default();
        let session = Uuid::now_v7();

        let first = store
            .append_event(session, "turn/started", json!({"turn": 1}))
            .await
            .unwrap();
        let second = store
            .append_event(session, "step/delta", json!({"text": "hi"}))
            .await
            .unwrap();
        let third = store
            .append_event(session, "turn/finished", json!({}))
            .await
            .unwrap();

        assert_eq!((first.seq, second.seq, third.seq), (0, 1, 2));
        assert_eq!(first.session_id, session);
        assert_eq!(first.kind, "turn/started");
        assert_eq!(first.payload, json!({"turn": 1}));
        assert_eq!(second.kind, "step/delta");
        assert_eq!(third.payload, json!({}));
        assert_ne!(first.id, second.id);
        assert_ne!(second.id, third.id);
        assert!(first.created_at <= second.created_at);
        assert!(second.created_at <= third.created_at);
    }

    #[tokio::test]
    async fn mock_event_log_lists_in_seq_order_and_resumes_after_seq() {
        let store = MockEventLogStore::default();
        let session = Uuid::now_v7();
        for i in 0..4 {
            store
                .append_event(session, "step", json!({"i": i}))
                .await
                .unwrap();
        }

        let all = store.list_events(session, None).await.unwrap();
        assert_eq!(
            all.iter().map(|e| e.seq).collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );
        assert_eq!(
            all.iter()
                .map(|e| e.payload["i"].as_i64().unwrap())
                .collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );

        let resumed = store.list_events(session, Some(1)).await.unwrap();
        assert_eq!(
            resumed.iter().map(|e| e.seq).collect::<Vec<_>>(),
            vec![2, 3]
        );
        assert_eq!(resumed[0].payload, json!({"i": 2}));

        let exhausted = store.list_events(session, Some(3)).await.unwrap();
        assert!(exhausted.is_empty());

        let before_first = store.list_events(session, Some(-1)).await.unwrap();
        assert_eq!(before_first.len(), 4);
    }

    #[tokio::test]
    async fn mock_event_log_isolates_sessions_and_unknown_is_empty() {
        let store = MockEventLogStore::default();
        let chat_a = Uuid::now_v7();
        let chat_b = Uuid::now_v7();
        let unknown = Uuid::now_v7();

        store
            .append_event(chat_a, "turn/started", json!({}))
            .await
            .unwrap();
        store
            .append_event(chat_a, "turn/finished", json!({}))
            .await
            .unwrap();
        let b_first = store
            .append_event(chat_b, "turn/started", json!({}))
            .await
            .unwrap();

        assert_eq!(b_first.seq, 0);
        let events_a = store.list_events(chat_a, None).await.unwrap();
        let events_b = store.list_events(chat_b, None).await.unwrap();
        assert_eq!(events_a.len(), 2);
        assert!(events_a.iter().all(|e| e.session_id == chat_a));
        assert_eq!(events_b.len(), 1);
        assert_eq!(events_b[0].id, b_first.id);
        assert!(store.list_events(unknown, None).await.unwrap().is_empty());
    }
}
