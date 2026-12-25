#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::Utc;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use crate::error::ServerError;
use crate::store::configs::SIGNUP_ENABLED_KEY;
use crate::store::{ConfigRecord, ConfigStore};

#[derive(Debug, Default)]
pub struct MockConfigStore {
    rows: Mutex<BTreeMap<String, ConfigRecord>>,
}

impl MockConfigStore {
    #[allow(clippy::missing_panics_doc)]
    pub fn insert(&self, key: &str, value: Value) {
        self.rows.lock().unwrap().insert(
            key.to_string(),
            ConfigRecord {
                key: key.to_string(),
                value,
                updated_at: Some(Utc::now()),
            },
        );
    }
}

#[async_trait]
impl ConfigStore for MockConfigStore {
    async fn get(&self, key: &str) -> Result<Option<ConfigRecord>, ServerError> {
        Ok(self.rows.lock().unwrap().get(key).cloned())
    }

    async fn get_many(&self, keys: &[&str]) -> Result<Vec<ConfigRecord>, ServerError> {
        let wanted: BTreeSet<&str> = keys.iter().copied().collect();
        Ok(self
            .rows
            .lock()
            .unwrap()
            .values()
            .filter(|r| wanted.contains(r.key.as_str()))
            .cloned()
            .collect())
    }

    async fn get_all(&self) -> Result<Vec<ConfigRecord>, ServerError> {
        Ok(self.rows.lock().unwrap().values().cloned().collect())
    }

    async fn get_namespace(&self, namespace: &str) -> Result<Vec<ConfigRecord>, ServerError> {
        let prefix = format!("{namespace}.");
        Ok(self
            .rows
            .lock()
            .unwrap()
            .values()
            .filter(|r| r.key.starts_with(&prefix))
            .cloned()
            .collect())
    }

    async fn upsert(&self, entries: Vec<(String, Value)>) -> Result<(), ServerError> {
        let mut map = self.rows.lock().unwrap();
        for (key, value) in entries {
            map.insert(
                key.clone(),
                ConfigRecord {
                    key,
                    value,
                    updated_at: Some(Utc::now()),
                },
            );
        }
        Ok(())
    }

    async fn get_signup_enabled(&self) -> Result<Option<bool>, ServerError> {
        Ok(self
            .rows
            .lock()
            .unwrap()
            .get(SIGNUP_ENABLED_KEY)
            .and_then(|r| r.value.as_bool()))
    }

    async fn set_signup_enabled(&self, enabled: bool) -> Result<(), ServerError> {
        self.upsert(vec![(SIGNUP_ENABLED_KEY.to_string(), Value::Bool(enabled))])
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn mock_config_upsert_get_roundtrip() {
        let store = MockConfigStore::default();
        store
            .upsert(vec![("folders.enable".into(), json!(true))])
            .await
            .unwrap();
        let row = store.get("folders.enable").await.unwrap().unwrap();
        assert_eq!(row.value, json!(true));
        assert!(row.updated_at.is_some());

        // Upsert overwrites the single row (key is the primary key).
        store
            .upsert(vec![("folders.enable".into(), json!(false))])
            .await
            .unwrap();
        assert_eq!(store.get_all().await.unwrap().len(), 1);
        assert_eq!(
            store.get("folders.enable").await.unwrap().unwrap().value,
            json!(false)
        );
    }

    #[tokio::test]
    async fn mock_config_missing_returns_none() {
        let store = MockConfigStore::default();
        assert!(store.get("ui.nope").await.unwrap().is_none());
        assert_eq!(store.get_many(&["ui.nope"]).await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn mock_config_get_many_omits_missing_sorted() {
        let store = MockConfigStore::default();
        store.insert("b.key", json!(2));
        store.insert("a.key", json!(1));
        let rows = store
            .get_many(&["b.key", "missing", "a.key"])
            .await
            .unwrap();
        let keys: Vec<_> = rows.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(keys, ["a.key", "b.key"]);
    }

    #[tokio::test]
    async fn mock_config_namespace_prefix() {
        let store = MockConfigStore::default();
        store.insert("ui.visibility", json!({"chat": true}));
        store.insert("ui_i18n.other", json!(1));
        store.insert("folders.enable", json!(true));
        let rows = store.get_namespace("ui").await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].key, "ui.visibility");
    }

    #[tokio::test]
    async fn mock_config_signup_flag_roundtrip() {
        let store = MockConfigStore::default();
        assert_eq!(store.get_signup_enabled().await.unwrap(), None);
        store.set_signup_enabled(false).await.unwrap();
        assert_eq!(store.get_signup_enabled().await.unwrap(), Some(false));
        store.set_signup_enabled(true).await.unwrap();
        assert_eq!(store.get_signup_enabled().await.unwrap(), Some(true));
    }
}
