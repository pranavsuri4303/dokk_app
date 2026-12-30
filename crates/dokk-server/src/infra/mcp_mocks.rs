#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{McpServerPatch, McpServerRecord, McpServerStore};

#[derive(Debug, Default)]
pub struct MockMcpServerStore {
    servers: Mutex<HashMap<Uuid, McpServerRecord>>,
}

#[async_trait]
impl McpServerStore for MockMcpServerStore {
    async fn list(&self, user_id: Uuid) -> Result<Vec<McpServerRecord>, ServerError> {
        let mut servers: Vec<_> = self
            .servers
            .lock()
            .unwrap()
            .values()
            .filter(|s| s.user_id == user_id)
            .cloned()
            .collect();
        servers.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.id.cmp(&b.id)));
        Ok(servers)
    }

    async fn get(&self, id: Uuid, user_id: Uuid) -> Result<Option<McpServerRecord>, ServerError> {
        Ok(self
            .servers
            .lock()
            .unwrap()
            .get(&id)
            .filter(|s| s.user_id == user_id)
            .cloned())
    }

    async fn create(&self, record: McpServerRecord) -> Result<McpServerRecord, ServerError> {
        self.servers
            .lock()
            .unwrap()
            .insert(record.id, record.clone());
        Ok(record)
    }

    async fn update(
        &self,
        id: Uuid,
        user_id: Uuid,
        patch: McpServerPatch,
    ) -> Result<McpServerRecord, ServerError> {
        let mut servers = self.servers.lock().unwrap();
        let Some(server) = servers.get_mut(&id) else {
            return Err(ServerError::NotFound("mcp server not found".into()));
        };
        if server.user_id != user_id {
            return Err(ServerError::NotFound("mcp server not found".into()));
        }
        if let Some(name) = patch.name {
            server.name = name;
        }
        if let Some(transport) = patch.transport {
            server.transport = transport;
        }
        if patch.command.is_some() {
            server.command = patch.command;
        }
        if patch.args.is_some() {
            server.args = patch.args;
        }
        if patch.env.is_some() {
            server.env = patch.env;
        }
        if patch.cwd.is_some() {
            server.cwd = patch.cwd;
        }
        if patch.url.is_some() {
            server.url = patch.url;
        }
        if let Some(enabled) = patch.enabled {
            server.enabled = enabled;
        }
        if patch.config.is_some() {
            server.config = patch.config;
        }
        server.updated_at = Utc::now();
        Ok(server.clone())
    }

    async fn delete(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        let mut servers = self.servers.lock().unwrap();
        let owned = servers.get(&id).is_some_and(|s| s.user_id == user_id);
        if owned {
            servers.remove(&id);
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use serde_json::json;

    fn record(user_id: Uuid, created_at: chrono::DateTime<Utc>) -> McpServerRecord {
        McpServerRecord {
            id: Uuid::now_v7(),
            user_id,
            name: "filesystem".into(),
            transport: "stdio".into(),
            command: Some("mcp-server-fs".into()),
            args: Some(json!(["/data"])),
            env: None,
            cwd: None,
            url: None,
            enabled: true,
            config: None,
            created_at,
            updated_at: created_at,
        }
    }

    #[tokio::test]
    async fn mock_mcp_create_get_roundtrip() {
        let store = MockMcpServerStore::default();
        let user = Uuid::now_v7();
        let rec = record(user, Utc::now() - Duration::seconds(30));

        let created = store.create(rec.clone()).await.unwrap();
        assert_eq!(created, rec);

        let found = store.get(rec.id, user).await.unwrap().unwrap();
        assert_eq!(found, rec);
        assert_eq!(found.transport, "stdio");
        assert!(found.enabled);

        assert!(store.get(Uuid::now_v7(), user).await.unwrap().is_none());
        assert!(store.get(rec.id, Uuid::now_v7()).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn mock_mcp_list_filters_user_and_orders_oldest_first() {
        let store = MockMcpServerStore::default();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let base = Utc::now();

        let older = record(owner, base - Duration::seconds(90));
        let newer = record(owner, base - Duration::seconds(60));
        let other_rec = record(other, base - Duration::seconds(120));
        for rec in [&older, &newer, &other_rec] {
            store.create(rec.clone()).await.unwrap();
        }

        let listed = store.list(owner).await.unwrap();
        assert_eq!(
            listed.iter().map(|s| s.id).collect::<Vec<_>>(),
            vec![older.id, newer.id]
        );
        let other_listed = store.list(other).await.unwrap();
        assert_eq!(
            other_listed.iter().map(|s| s.id).collect::<Vec<_>>(),
            vec![other_rec.id]
        );
        assert!(store.list(Uuid::now_v7()).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn mock_mcp_update_applies_only_present_fields() {
        let store = MockMcpServerStore::default();
        let user = Uuid::now_v7();
        let rec = record(user, Utc::now() - Duration::seconds(60));
        store.create(rec.clone()).await.unwrap();

        let updated = store
            .update(
                rec.id,
                user,
                McpServerPatch {
                    name: Some("renamed".into()),
                    enabled: Some(false),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(updated.name, "renamed");
        assert!(!updated.enabled);
        assert_eq!(updated.transport, rec.transport);
        assert_eq!(updated.command, rec.command);
        assert!(updated.updated_at >= rec.updated_at);

        let missing = store
            .update(Uuid::now_v7(), user, McpServerPatch::default())
            .await;
        assert!(matches!(missing, Err(ServerError::NotFound(_))));
    }

    #[tokio::test]
    async fn mock_mcp_delete_and_ownership_isolation() {
        let store = MockMcpServerStore::default();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let rec = record(owner, Utc::now() - Duration::seconds(60));
        store.create(rec.clone()).await.unwrap();

        assert!(store.list(other).await.unwrap().is_empty());
        assert!(store.get(rec.id, other).await.unwrap().is_none());
        assert!(!store.delete(rec.id, other).await.unwrap());
        assert!(matches!(
            store
                .update(
                    rec.id,
                    other,
                    McpServerPatch {
                        name: Some("hijacked".into()),
                        ..Default::default()
                    }
                )
                .await,
            Err(ServerError::NotFound(_))
        ));

        assert_eq!(store.list(owner).await.unwrap().len(), 1);
        assert!(store.delete(rec.id, owner).await.unwrap());
        assert!(!store.delete(rec.id, owner).await.unwrap());
        assert!(store.list(owner).await.unwrap().is_empty());
    }
}
