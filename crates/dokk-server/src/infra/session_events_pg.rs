//! Postgres adapter for [`EventLogStore`] (table `session_events`, migration 0005).
#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{EventLogStore, SessionEventRecord};

#[derive(Debug, sqlx::FromRow)]
pub struct SessionEventRow {
    id: Uuid,
    session_id: Uuid,
    seq: i64,
    kind: String,
    payload: serde_json::Value,
    created_at: DateTime<Utc>,
}

impl From<SessionEventRow> for SessionEventRecord {
    fn from(r: SessionEventRow) -> Self {
        Self {
            id: r.id,
            session_id: r.session_id,
            seq: r.seq,
            kind: r.kind,
            payload: r.payload,
            created_at: r.created_at,
        }
    }
}

#[derive(Clone)]
pub struct PgEventLogStore {
    pool: PgPool,
}

impl PgEventLogStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl EventLogStore for PgEventLogStore {
    async fn append_event(
        &self,
        session_id: Uuid,
        kind: &str,
        payload: serde_json::Value,
    ) -> Result<SessionEventRecord, ServerError> {
        let row = sqlx::query_as::<_, SessionEventRow>(
            "INSERT INTO session_events (session_id, seq, kind, payload) VALUES ($1, (SELECT COALESCE(MAX(seq) + 1, 0) FROM session_events WHERE session_id = $1), $2, $3) RETURNING id, session_id, seq, kind, payload, created_at",
        )
        .bind(session_id)
        .bind(kind)
        .bind(payload)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(row.into())
    }

    async fn list_events(
        &self,
        session_id: Uuid,
        after_seq: Option<i64>,
    ) -> Result<Vec<SessionEventRecord>, ServerError> {
        let rows = sqlx::query_as::<_, SessionEventRow>(
            "SELECT id, session_id, seq, kind, payload, created_at FROM session_events WHERE session_id = $1 AND ($2::bigint IS NULL OR seq > $2) ORDER BY seq",
        )
        .bind(session_id)
        .bind(after_seq)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ServerError::Database(e.to_string()))?;
        Ok(rows.into_iter().map(Into::into).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::require_db;
    use serde_json::json;

    async fn connect(url: &str) -> PgPool {
        crate::infra::migrated_test_pool(url).await
    }

    async fn insert_test_chat(pool: &PgPool, chat_id: Uuid, user_id: Uuid) {
        sqlx::query(
            "INSERT INTO chats (id, user_id, title, created_at, updated_at) VALUES ($1, $2, $3, now(), now())",
        )
        .bind(chat_id)
        .bind(user_id)
        .bind("PG Test Chat")
        .execute(pool)
        .await
        .expect("insert test chat");
    }

    #[tokio::test]
    async fn pg_event_log_append_assigns_monotonic_seq_and_returns_row() {
        let pool = connect(&require_db!()).await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let session = Uuid::now_v7();
        insert_test_chat(&pool, session, uid).await;
        let store = PgEventLogStore::new(pool);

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

        // `COALESCE(MAX(seq) + 1, 0)` starts a fresh session at seq 0.
        assert_eq!((first.seq, second.seq, third.seq), (0, 1, 2));
        assert_eq!(first.session_id, session);
        assert_eq!(first.kind, "turn/started");
        assert_eq!(first.payload, json!({"turn": 1}));
        assert_eq!(second.kind, "step/delta");
        assert_eq!(second.payload, json!({"text": "hi"}));
        assert_eq!(third.payload, json!({}));
        assert_ne!(first.id, second.id);
        assert_ne!(second.id, third.id);
        assert!(first.created_at <= second.created_at);
        assert!(second.created_at <= third.created_at);
    }

    #[tokio::test]
    async fn pg_event_log_lists_ordered_and_resumes_after_seq() {
        let pool = connect(&require_db!()).await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let session = Uuid::now_v7();
        insert_test_chat(&pool, session, uid).await;
        let store = PgEventLogStore::new(pool);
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

        let resumed = store.list_events(session, Some(2)).await.unwrap();
        assert_eq!(
            resumed.iter().map(|e| e.seq).collect::<Vec<_>>(),
            vec![3, 4]
        );
        assert_eq!(resumed[0].payload, json!({"i": 2}));

        let exhausted = store.list_events(session, Some(4)).await.unwrap();
        assert!(exhausted.is_empty());

        let before_first = store.list_events(session, Some(0)).await.unwrap();
        assert_eq!(before_first.len(), 4);
    }

    #[tokio::test]
    async fn pg_event_log_isolates_sessions_and_unknown_is_empty() {
        let pool = connect(&require_db!()).await;
        let uid = Uuid::now_v7();
        crate::infra::insert_test_user(&pool, uid).await;
        let chat_a = Uuid::now_v7();
        let chat_b = Uuid::now_v7();
        insert_test_chat(&pool, chat_a, uid).await;
        insert_test_chat(&pool, chat_b, uid).await;
        let store = PgEventLogStore::new(pool);

        store
            .append_event(chat_a, "turn/started", json!({"chat": "a"}))
            .await
            .unwrap();
        store
            .append_event(chat_a, "turn/finished", json!({"chat": "a"}))
            .await
            .unwrap();
        let b_first = store
            .append_event(chat_b, "turn/started", json!({"chat": "b"}))
            .await
            .unwrap();
        assert_eq!(b_first.seq, 0);

        let events_a = store.list_events(chat_a, None).await.unwrap();
        let events_b = store.list_events(chat_b, None).await.unwrap();
        assert_eq!(events_a.len(), 2);
        assert!(events_a.iter().all(|e| e.session_id == chat_a));
        assert_eq!(events_b.len(), 1);
        assert_eq!(events_b[0].id, b_first.id);
        assert!(store
            .list_events(Uuid::now_v7(), None)
            .await
            .unwrap()
            .is_empty());
    }
}
