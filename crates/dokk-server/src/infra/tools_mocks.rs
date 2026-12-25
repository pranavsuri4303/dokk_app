#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{ToolServerPatch, ToolServerRecord, ToolServerStore};

#[derive(Debug, Default)]
pub struct MockToolServerStore {
    servers: Mutex<HashMap<Uuid, ToolServerRecord>>,
}

impl MockToolServerStore {
    #[allow(clippy::missing_panics_doc)]
    pub fn insert(&self, record: ToolServerRecord) {
        self.servers.lock().unwrap().insert(record.id, record);
    }
}

#[async_trait]
impl ToolServerStore for MockToolServerStore {
    async fn list_tool_servers(&self, user_id: Uuid) -> Result<Vec<ToolServerRecord>, ServerError> {
        let mut list: Vec<_> = self
            .servers
            .lock()
            .unwrap()
            .values()
            .filter(|s| s.user_id == user_id)
            .cloned()
            .collect();
        list.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.id.cmp(&b.id)));
        Ok(list)
    }

    async fn get_tool_server(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<ToolServerRecord>, ServerError> {
        Ok(self
            .servers
            .lock()
            .unwrap()
            .get(&id)
            .filter(|s| s.user_id == user_id)
            .cloned())
    }

    async fn create_tool_server(
        &self,
        record: ToolServerRecord,
    ) -> Result<ToolServerRecord, ServerError> {
        self.servers
            .lock()
            .unwrap()
            .insert(record.id, record.clone());
        Ok(record)
    }

    async fn update_tool_server(
        &self,
        id: Uuid,
        user_id: Uuid,
        patch: ToolServerPatch,
    ) -> Result<ToolServerRecord, ServerError> {
        let mut map = self.servers.lock().unwrap();
        let server = map
            .get_mut(&id)
            .filter(|s| s.user_id == user_id)
            .ok_or_else(|| ServerError::NotFound("tool server not found".into()))?;
        if let Some(name) = patch.name {
            server.name = name;
        }
        if let Some(url) = patch.url {
            server.url = url;
        }
        if let Some(config) = patch.config {
            server.config = Some(config);
        }
        server.updated_at = Utc::now();
        Ok(server.clone())
    }

    async fn delete_tool_server(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        let mut map = self.servers.lock().unwrap();
        if map.get(&id).is_none_or(|s| s.user_id != user_id) {
            return Ok(false);
        }
        Ok(map.remove(&id).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn record(user_id: Uuid) -> ToolServerRecord {
        let now = Utc::now();
        ToolServerRecord {
            id: Uuid::now_v7(),
            user_id,
            name: "Docs MCP".into(),
            url: "https://mcp.example.test/sse".into(),
            config: Some(json!({"type": "mcp"})),
            created_at: now,
            updated_at: now,
        }
    }

    #[tokio::test]
    async fn mock_tool_server_crud_roundtrip() {
        let store = MockToolServerStore::default();
        let uid = Uuid::now_v7();
        let rec = record(uid);
        let created = store.create_tool_server(rec.clone()).await.unwrap();
        assert_eq!(created, rec);

        let found = store.get_tool_server(rec.id, uid).await.unwrap().unwrap();
        assert_eq!(found.name, "Docs MCP");
        assert_eq!(found.config, Some(json!({"type": "mcp"})));

        let listed = store.list_tool_servers(uid).await.unwrap();
        assert_eq!(listed.len(), 1);

        let updated = store
            .update_tool_server(
                rec.id,
                uid,
                ToolServerPatch {
                    name: Some("Renamed MCP".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(updated.name, "Renamed MCP");
        assert_eq!(updated.url, rec.url);
        assert_eq!(updated.config, rec.config);

        assert!(store.delete_tool_server(rec.id, uid).await.unwrap());
        assert!(store.get_tool_server(rec.id, uid).await.unwrap().is_none());
        assert!(store.list_tool_servers(uid).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn mock_tool_server_missing_returns_none() {
        let store = MockToolServerStore::default();
        let uid = Uuid::now_v7();
        let id = Uuid::now_v7();
        assert!(store.get_tool_server(id, uid).await.unwrap().is_none());
        assert!(!store.delete_tool_server(id, uid).await.unwrap());
        let err = store
            .update_tool_server(id, uid, ToolServerPatch::default())
            .await
            .unwrap_err();
        assert!(matches!(err, ServerError::NotFound(_)));
    }

    #[tokio::test]
    async fn mock_tool_server_ownership_isolation() {
        let store = MockToolServerStore::default();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let rec = record(owner);
        store.create_tool_server(rec.clone()).await.unwrap();

        assert!(store.list_tool_servers(other).await.unwrap().is_empty());
        assert!(store
            .get_tool_server(rec.id, other)
            .await
            .unwrap()
            .is_none());
        assert!(matches!(
            store
                .update_tool_server(
                    rec.id,
                    other,
                    ToolServerPatch {
                        name: Some("Hijacked".into()),
                        ..Default::default()
                    }
                )
                .await,
            Err(ServerError::NotFound(_))
        ));
        assert!(!store.delete_tool_server(rec.id, other).await.unwrap());

        assert_eq!(store.list_tool_servers(owner).await.unwrap().len(), 1);
        assert_eq!(
            store
                .get_tool_server(rec.id, owner)
                .await
                .unwrap()
                .unwrap()
                .name,
            "Docs MCP"
        );
    }

    #[tokio::test]
    async fn mock_tool_server_update_partial_and_bump() {
        let store = MockToolServerStore::default();
        let uid = Uuid::now_v7();
        let mut rec = record(uid);
        rec.created_at = Utc::now() - chrono::Duration::seconds(60);
        rec.updated_at = rec.created_at;
        store.create_tool_server(rec.clone()).await.unwrap();

        let updated = store
            .update_tool_server(
                rec.id,
                uid,
                ToolServerPatch {
                    url: Some("https://mcp.example.test/v2".into()),
                    config: Some(json!({"enable": true})),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(updated.name, rec.name);
        assert_eq!(updated.url, "https://mcp.example.test/v2");
        assert_eq!(updated.config, Some(json!({"enable": true})));
        assert_eq!(updated.created_at, rec.created_at);
        assert!(updated.updated_at > rec.updated_at);
    }

    #[tokio::test]
    async fn mock_tool_server_duplicate_names_allowed() {
        // tool_servers has no unique(user_id, name) constraint in migration 0001.
        let store = MockToolServerStore::default();
        let uid = Uuid::now_v7();
        let a = record(uid);
        let mut b = record(uid);
        b.name = a.name.clone();
        store.create_tool_server(a).await.unwrap();
        store.create_tool_server(b).await.unwrap();
        assert_eq!(store.list_tool_servers(uid).await.unwrap().len(), 2);
    }
}
