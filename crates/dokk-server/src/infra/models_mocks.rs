//! In-memory mock store for `ModelStore`.
#![allow(missing_docs)]
use async_trait::async_trait;
use std::collections::HashMap;
use tokio::sync::Mutex as AsyncMutex;

use crate::error::ServerError;
use crate::store::{ModelRecord, ModelStore};

#[derive(Default)]
pub struct MockModelStore {
    models: AsyncMutex<HashMap<String, ModelRecord>>,
}

impl MockModelStore {
    pub async fn insert(&self, record: ModelRecord) {
        self.models.lock().await.insert(record.id.clone(), record);
    }
}

#[async_trait]
impl ModelStore for MockModelStore {
    async fn list_models(&self) -> Result<Vec<ModelRecord>, ServerError> {
        let map = self.models.lock().await;
        let mut models: Vec<_> = map.values().cloned().collect();
        models.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
        Ok(models)
    }

    async fn get_model(&self, id: &str) -> Result<Option<ModelRecord>, ServerError> {
        Ok(self.models.lock().await.get(id).cloned())
    }

    async fn create_model(&self, record: ModelRecord) -> Result<ModelRecord, ServerError> {
        let mut map = self.models.lock().await;
        if map.contains_key(&record.id) {
            return Err(ServerError::Conflict("model id already exists".into()));
        }
        map.insert(record.id.clone(), record.clone());
        Ok(record)
    }

    async fn update_model(
        &self,
        id: &str,
        record: ModelRecord,
    ) -> Result<Option<ModelRecord>, ServerError> {
        let mut map = self.models.lock().await;
        if let Some(existing) = map.get_mut(id) {
            existing.name = record.name;
            existing.base_model_id = record.base_model_id;
            existing.meta = record.meta;
            existing.params = record.params;
            existing.is_active = record.is_active;
            existing.updated_at = record.updated_at;
            return Ok(Some(existing.clone()));
        }
        Ok(None)
    }

    async fn delete_model(&self, id: &str) -> Result<bool, ServerError> {
        Ok(self.models.lock().await.remove(id).is_some())
    }

    async fn toggle_model(&self, id: &str) -> Result<Option<ModelRecord>, ServerError> {
        let mut map = self.models.lock().await;
        if let Some(m) = map.get_mut(id) {
            m.is_active = !m.is_active;
            m.updated_at = chrono::Utc::now();
            return Ok(Some(m.clone()));
        }
        Ok(None)
    }
}
