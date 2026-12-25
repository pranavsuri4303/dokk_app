#![allow(missing_docs)]
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{PromptHistoryRecord, PromptRecord, PromptStore};

#[derive(Debug, Default)]
pub struct MockPromptStore {
    prompts: Mutex<HashMap<Uuid, PromptRecord>>,
    history: Mutex<HashMap<Uuid, PromptHistoryRecord>>,
}

impl MockPromptStore {
    fn command_taken(
        prompts: &HashMap<Uuid, PromptRecord>,
        user_id: Uuid,
        command: &str,
        exclude: Option<Uuid>,
    ) -> bool {
        prompts
            .values()
            .any(|p| p.user_id == user_id && p.command == command && Some(p.id) != exclude)
    }
}

#[async_trait]
impl PromptStore for MockPromptStore {
    async fn get_prompt(&self, id: Uuid) -> Result<Option<PromptRecord>, ServerError> {
        Ok(self.prompts.lock().unwrap().get(&id).cloned())
    }

    async fn get_prompt_by_command(
        &self,
        user_id: Uuid,
        command: &str,
    ) -> Result<Option<PromptRecord>, ServerError> {
        Ok(self
            .prompts
            .lock()
            .unwrap()
            .values()
            .find(|p| p.user_id == user_id && p.command == command)
            .cloned())
    }

    async fn list_prompts(&self, user_id: Uuid) -> Result<Vec<PromptRecord>, ServerError> {
        let mut list: Vec<_> = self
            .prompts
            .lock()
            .unwrap()
            .values()
            .filter(|p| p.user_id == user_id && p.is_active)
            .cloned()
            .collect();
        list.sort_by(|a, b| {
            b.updated_at
                .cmp(&a.updated_at)
                .then_with(|| b.id.cmp(&a.id))
        });
        Ok(list)
    }

    async fn create_prompt(&self, record: PromptRecord) -> Result<PromptRecord, ServerError> {
        let mut map = self.prompts.lock().unwrap();
        if Self::command_taken(&map, record.user_id, &record.command, None) {
            return Err(ServerError::Conflict("command already taken".into()));
        }
        map.insert(record.id, record.clone());
        Ok(record)
    }

    async fn save_prompt(&self, record: PromptRecord) -> Result<PromptRecord, ServerError> {
        let mut map = self.prompts.lock().unwrap();
        if map
            .get(&record.id)
            .is_none_or(|p| p.user_id != record.user_id)
        {
            return Err(ServerError::NotFound("prompt not found".into()));
        }
        if Self::command_taken(&map, record.user_id, &record.command, Some(record.id)) {
            return Err(ServerError::Conflict("command already taken".into()));
        }
        map.insert(record.id, record.clone());
        Ok(record)
    }

    async fn delete_prompt(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        let mut map = self.prompts.lock().unwrap();
        if map.get(&id).is_none_or(|p| p.user_id != user_id) {
            return Ok(false);
        }
        map.remove(&id);
        self.history
            .lock()
            .unwrap()
            .retain(|_, h| h.prompt_id != id);
        Ok(true)
    }

    async fn create_history_entry(
        &self,
        entry: PromptHistoryRecord,
    ) -> Result<PromptHistoryRecord, ServerError> {
        self.history.lock().unwrap().insert(entry.id, entry.clone());
        Ok(entry)
    }

    async fn get_history_entry(
        &self,
        id: Uuid,
    ) -> Result<Option<PromptHistoryRecord>, ServerError> {
        Ok(self.history.lock().unwrap().get(&id).cloned())
    }

    async fn latest_history_entry(
        &self,
        prompt_id: Uuid,
    ) -> Result<Option<PromptHistoryRecord>, ServerError> {
        Ok(self
            .history
            .lock()
            .unwrap()
            .values()
            .filter(|h| h.prompt_id == prompt_id)
            .max_by(|a, b| {
                a.created_at
                    .cmp(&b.created_at)
                    .then_with(|| a.id.cmp(&b.id))
            })
            .cloned())
    }

    async fn list_history(
        &self,
        prompt_id: Uuid,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<PromptHistoryRecord>, ServerError> {
        let mut list: Vec<_> = self
            .history
            .lock()
            .unwrap()
            .values()
            .filter(|h| h.prompt_id == prompt_id)
            .cloned()
            .collect();
        list.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| b.id.cmp(&a.id))
        });
        Ok(list
            .into_iter()
            .skip(usize::try_from(offset.max(0)).unwrap_or(usize::MAX))
            .take(usize::try_from(limit.max(0)).unwrap_or(usize::MAX))
            .collect())
    }

    async fn delete_history_entry(&self, id: Uuid, prompt_id: Uuid) -> Result<bool, ServerError> {
        let mut map = self.history.lock().unwrap();
        if map.get(&id).is_none_or(|h| h.prompt_id != prompt_id) {
            return Ok(false);
        }
        let Some(removed) = map.remove(&id) else {
            return Ok(false);
        };
        for entry in map.values_mut() {
            if entry.parent_id == Some(id) {
                entry.parent_id = removed.parent_id;
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use serde_json::json;

    fn prompt(uid: Uuid, command: &str) -> PromptRecord {
        let now = Utc::now();
        PromptRecord {
            id: Uuid::now_v7(),
            user_id: uid,
            command: command.into(),
            name: "Name".into(),
            content: "v1".into(),
            data: json!({}),
            meta: json!({}),
            is_active: true,
            version_id: None,
            created_at: now,
            updated_at: now,
        }
    }

    fn entry(pid: Uuid, uid: Uuid, parent_id: Option<Uuid>, content: &str) -> PromptHistoryRecord {
        PromptHistoryRecord {
            id: Uuid::now_v7(),
            prompt_id: pid,
            parent_id,
            snapshot: json!({"content": content}),
            user_id: uid,
            commit_message: None,
            created_at: Utc::now(),
        }
    }

    #[tokio::test]
    async fn mock_prompt_crud_roundtrip() {
        let store = MockPromptStore::default();
        let uid = Uuid::now_v7();
        let rec = prompt(uid, "summarize");
        let created = store.create_prompt(rec.clone()).await.unwrap();
        assert_eq!(created.id, rec.id);
        assert_eq!(
            store.get_prompt(rec.id).await.unwrap().unwrap().command,
            "summarize"
        );
        assert_eq!(
            store
                .get_prompt_by_command(uid, "summarize")
                .await
                .unwrap()
                .unwrap()
                .id,
            rec.id
        );
        let mut updated = created.clone();
        updated.content = "v2".into();
        updated.is_active = false;
        let saved = store.save_prompt(updated).await.unwrap();
        assert_eq!(saved.content, "v2");
        assert_eq!(store.list_prompts(uid).await.unwrap().len(), 0);
        assert!(store.delete_prompt(rec.id, uid).await.unwrap());
        assert!(store.get_prompt(rec.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn mock_prompt_command_unique_per_user() {
        let store = MockPromptStore::default();
        let (u1, u2) = (Uuid::now_v7(), Uuid::now_v7());
        let first = store.create_prompt(prompt(u1, "cmd")).await.unwrap();
        assert!(store.create_prompt(prompt(u1, "cmd")).await.is_err());
        assert!(store.create_prompt(prompt(u2, "cmd")).await.is_ok());

        let mut renamed = first.clone();
        renamed.command = "other".into();
        store.create_prompt(prompt(u1, "other")).await.unwrap();
        assert!(store.save_prompt(renamed).await.is_err());
    }

    #[tokio::test]
    async fn mock_prompt_ownership_enforced() {
        let store = MockPromptStore::default();
        let (u1, u2) = (Uuid::now_v7(), Uuid::now_v7());
        let rec = store.create_prompt(prompt(u1, "mine")).await.unwrap();
        let mut hijack = rec.clone();
        hijack.user_id = u2;
        assert!(store.save_prompt(hijack).await.is_err());
        assert!(!store.delete_prompt(rec.id, u2).await.unwrap());
        assert_eq!(store.list_prompts(u2).await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn mock_prompt_missing_returns_none() {
        let store = MockPromptStore::default();
        assert!(store.get_prompt(Uuid::now_v7()).await.unwrap().is_none());
        assert!(store
            .get_history_entry(Uuid::now_v7())
            .await
            .unwrap()
            .is_none());
        assert!(store
            .latest_history_entry(Uuid::now_v7())
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn mock_prompt_history_chain_list_and_reparent() {
        let store = MockPromptStore::default();
        let uid = Uuid::now_v7();
        let rec = store.create_prompt(prompt(uid, "cmd")).await.unwrap();
        let e1 = store
            .create_history_entry(entry(rec.id, uid, None, "v1"))
            .await
            .unwrap();
        let e2 = store
            .create_history_entry(entry(rec.id, uid, Some(e1.id), "v2"))
            .await
            .unwrap();
        let e3 = store
            .create_history_entry(entry(rec.id, uid, Some(e2.id), "v3"))
            .await
            .unwrap();
        assert_eq!(
            store
                .latest_history_entry(rec.id)
                .await
                .unwrap()
                .unwrap()
                .id,
            e3.id
        );
        let all = store.list_history(rec.id, 20, 0).await.unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].id, e3.id);
        let page = store.list_history(rec.id, 1, 1).await.unwrap();
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].id, e2.id);

        assert!(store.delete_history_entry(e2.id, rec.id).await.unwrap());
        let reparented = store.get_history_entry(e3.id).await.unwrap().unwrap();
        assert_eq!(reparented.parent_id, Some(e1.id));
        assert!(!store
            .delete_history_entry(e3.id, Uuid::now_v7())
            .await
            .unwrap());

        store.delete_prompt(rec.id, uid).await.unwrap();
        assert!(store.get_history_entry(e1.id).await.unwrap().is_none());
    }
}
