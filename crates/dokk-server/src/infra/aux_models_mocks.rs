#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::Utc;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{AuxModelPrefRecord, AuxModelStore};

#[derive(Debug, Default)]
pub struct MockAuxModelStore {
    prefs: Mutex<HashMap<(Uuid, String), AuxModelPrefRecord>>,
}

#[async_trait]
impl AuxModelStore for MockAuxModelStore {
    async fn list(&self, user_id: Uuid) -> Result<Vec<AuxModelPrefRecord>, ServerError> {
        let mut rows: Vec<_> = self
            .prefs
            .lock()
            .unwrap()
            .values()
            .filter(|record| record.user_id == user_id)
            .cloned()
            .collect();
        rows.sort_by(|a, b| a.task.cmp(&b.task).then(a.id.cmp(&b.id)));
        Ok(rows)
    }

    async fn get(
        &self,
        user_id: Uuid,
        task: &str,
    ) -> Result<Option<AuxModelPrefRecord>, ServerError> {
        Ok(self
            .prefs
            .lock()
            .unwrap()
            .get(&(user_id, task.to_string()))
            .cloned())
    }

    async fn upsert(
        &self,
        user_id: Uuid,
        task: &str,
        model_route: Value,
        effort: Option<&str>,
    ) -> Result<AuxModelPrefRecord, ServerError> {
        let mut prefs = self.prefs.lock().unwrap();
        let key = (user_id, task.to_string());
        // Matches the SQL `ON CONFLICT (user_id, task) DO UPDATE`: keep the
        // row id, overwrite route/effort, bump `updated_at`.
        let id = prefs
            .get(&key)
            .map_or_else(Uuid::now_v7, |record| record.id);
        let record = AuxModelPrefRecord {
            id,
            user_id,
            task: task.to_string(),
            model_route,
            effort: effort.map(str::to_string),
            updated_at: Utc::now(),
        };
        prefs.insert(key, record.clone());
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn mock_aux_model_upsert_overwrites_single_row_per_user_task() {
        let store = MockAuxModelStore::default();
        let user = Uuid::now_v7();
        let route = json!({"provider": "openai", "model": "gpt-4.1-mini"});

        let first = store
            .upsert(user, "session-title", route.clone(), Some("low"))
            .await
            .unwrap();
        assert_eq!(first.user_id, user);
        assert_eq!(first.task, "session-title");
        assert_eq!(first.model_route, route);
        assert_eq!(first.effort.as_deref(), Some("low"));

        let second = store
            .upsert(user, "session-title", json!("auxiliary"), None)
            .await
            .unwrap();
        assert_eq!(second.id, first.id);
        assert_eq!(second.model_route, json!("auxiliary"));
        assert_eq!(second.effort, None);
        assert!(second.updated_at >= first.updated_at);

        let rows = store.list(user).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0], second);
        assert_eq!(
            store.get(user, "session-title").await.unwrap(),
            Some(second)
        );
    }

    #[tokio::test]
    async fn mock_aux_model_scopes_rows_by_user_and_task() {
        let store = MockAuxModelStore::default();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();

        let translation = store
            .upsert(owner, "translation", json!("primary"), Some("high"))
            .await
            .unwrap();
        let title = store
            .upsert(
                owner,
                "session-title",
                json!({"provider": "anthropic", "model": "claude-haiku"}),
                None,
            )
            .await
            .unwrap();
        let other_title = store
            .upsert(other, "session-title", json!("auxiliary"), None)
            .await
            .unwrap();

        let owner_rows = store.list(owner).await.unwrap();
        assert_eq!(
            owner_rows
                .iter()
                .map(|record| record.task.as_str())
                .collect::<Vec<_>>(),
            vec!["session-title", "translation"]
        );
        assert_eq!(owner_rows[0], title);
        assert_eq!(owner_rows[1], translation);
        assert_eq!(store.list(other).await.unwrap(), vec![other_title]);
        assert!(store.list(Uuid::now_v7()).await.unwrap().is_empty());
        assert!(store.get(owner, "compaction").await.unwrap().is_none());
        assert!(store.get(other, "translation").await.unwrap().is_none());
    }
}
