#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{WorkspaceRecord, WorkspaceResourceRecord, WorkspaceStore};

#[derive(Debug, Clone)]
struct StoredWorkspace {
    record: WorkspaceRecord,
    resources: Vec<WorkspaceResourceRecord>,
}

#[derive(Debug, Default)]
pub struct MockWorkspaceStore {
    workspaces: Mutex<HashMap<Uuid, StoredWorkspace>>,
}

fn normalize_resources(
    workspace_id: Uuid,
    resources: Vec<WorkspaceResourceRecord>,
) -> Vec<WorkspaceResourceRecord> {
    resources
        .into_iter()
        .enumerate()
        .map(|(idx, mut resource)| {
            resource.workspace_id = workspace_id;
            resource.is_main = idx == 0;
            resource.position = i32::try_from(idx).unwrap_or(i32::MAX);
            resource
        })
        .collect()
}

#[async_trait]
impl WorkspaceStore for MockWorkspaceStore {
    async fn list(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<(WorkspaceRecord, Vec<WorkspaceResourceRecord>)>, ServerError> {
        let mut rows: Vec<_> = self
            .workspaces
            .lock()
            .unwrap()
            .values()
            .filter(|w| w.record.user_id == user_id)
            .map(|w| (w.record.clone(), w.resources.clone()))
            .collect();
        rows.sort_by(|a, b| {
            b.0.created_at
                .cmp(&a.0.created_at)
                .then_with(|| b.0.id.cmp(&a.0.id))
        });
        Ok(rows)
    }

    async fn get(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<(WorkspaceRecord, Vec<WorkspaceResourceRecord>)>, ServerError> {
        Ok(self
            .workspaces
            .lock()
            .unwrap()
            .get(&id)
            .filter(|w| w.record.user_id == user_id)
            .map(|w| (w.record.clone(), w.resources.clone())))
    }

    async fn create(
        &self,
        record: WorkspaceRecord,
        resources: Vec<WorkspaceResourceRecord>,
    ) -> Result<(WorkspaceRecord, Vec<WorkspaceResourceRecord>), ServerError> {
        let mut workspaces = self.workspaces.lock().unwrap();
        if workspaces.contains_key(&record.id) {
            return Err(ServerError::Conflict("workspace already exists".into()));
        }
        let resources = normalize_resources(record.id, resources);
        workspaces.insert(
            record.id,
            StoredWorkspace {
                record: record.clone(),
                resources: resources.clone(),
            },
        );
        Ok((record, resources))
    }

    async fn rename(
        &self,
        id: Uuid,
        user_id: Uuid,
        title: &str,
    ) -> Result<Option<WorkspaceRecord>, ServerError> {
        let mut workspaces = self.workspaces.lock().unwrap();
        let Some(stored) = workspaces.get_mut(&id) else {
            return Ok(None);
        };
        if stored.record.user_id != user_id {
            return Ok(None);
        }
        title.clone_into(&mut stored.record.title);
        stored.record.updated_at = Utc::now();
        Ok(Some(stored.record.clone()))
    }

    async fn delete(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        let mut workspaces = self.workspaces.lock().unwrap();
        let owned = workspaces
            .get(&id)
            .is_some_and(|w| w.record.user_id == user_id);
        if owned {
            workspaces.remove(&id);
        }
        Ok(owned)
    }

    async fn set_resources(
        &self,
        id: Uuid,
        user_id: Uuid,
        resources: Vec<WorkspaceResourceRecord>,
    ) -> Result<Option<(WorkspaceRecord, Vec<WorkspaceResourceRecord>)>, ServerError> {
        let mut workspaces = self.workspaces.lock().unwrap();
        let Some(stored) = workspaces.get_mut(&id) else {
            return Ok(None);
        };
        if stored.record.user_id != user_id {
            return Ok(None);
        }
        stored.resources = normalize_resources(id, resources);
        stored.record.updated_at = Utc::now();
        Ok(Some((stored.record.clone(), stored.resources.clone())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Duration};

    fn workspace(user_id: Uuid, title: &str, created_at: DateTime<Utc>) -> WorkspaceRecord {
        WorkspaceRecord {
            id: Uuid::now_v7(),
            user_id,
            title: title.into(),
            created_at,
            updated_at: created_at,
        }
    }

    fn resource(workspace_id: Uuid, path: &str, position: i32) -> WorkspaceResourceRecord {
        WorkspaceResourceRecord {
            id: Uuid::now_v7(),
            workspace_id,
            path: path.into(),
            is_main: position == 0,
            position,
        }
    }

    #[tokio::test]
    async fn mock_workspace_create_get_list_keeps_registry_order_and_ownership() {
        let store = MockWorkspaceStore::default();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let base = Utc::now();

        let older = workspace(owner, "older", base - Duration::seconds(30));
        let newer = workspace(owner, "newer", base - Duration::seconds(10));
        let foreign = workspace(other, "foreign", base - Duration::seconds(5));

        // Caller-supplied flags are normalized: only the first resource is main.
        let older_res = vec![
            WorkspaceResourceRecord {
                is_main: false,
                position: 7,
                ..resource(older.id, "/work/older", 0)
            },
            WorkspaceResourceRecord {
                is_main: true,
                position: 9,
                ..resource(older.id, "/work/extra", 1)
            },
        ];
        let (created, stored_res) = store.create(older.clone(), older_res).await.unwrap();
        assert_eq!(created, older);
        assert_eq!(stored_res.len(), 2);
        assert!(stored_res[0].is_main);
        assert_eq!(stored_res[0].position, 0);
        assert_eq!(stored_res[0].path, "/work/older");
        assert!(!stored_res[1].is_main);
        assert_eq!(stored_res[1].position, 1);
        assert_eq!(stored_res[1].path, "/work/extra");

        store
            .create(newer.clone(), vec![resource(newer.id, "/work/newer", 0)])
            .await
            .unwrap();
        store
            .create(
                foreign.clone(),
                vec![resource(foreign.id, "/work/foreign", 0)],
            )
            .await
            .unwrap();

        let listed = store.list(owner).await.unwrap();
        assert_eq!(
            listed.iter().map(|(r, _)| r.id).collect::<Vec<_>>(),
            vec![newer.id, older.id]
        );
        assert_eq!(listed[1].1.len(), 2);
        assert_eq!(
            listed[0]
                .1
                .iter()
                .map(|r| r.path.as_str())
                .collect::<Vec<_>>(),
            vec!["/work/newer"]
        );

        let other_list = store.list(other).await.unwrap();
        assert_eq!(
            other_list.iter().map(|(r, _)| r.id).collect::<Vec<_>>(),
            vec![foreign.id]
        );
        assert!(store.list(Uuid::now_v7()).await.unwrap().is_empty());

        let found = store.get(older.id, owner).await.unwrap().unwrap();
        assert_eq!(found.0, older);
        assert_eq!(found.1, stored_res);
        assert!(store.get(older.id, other).await.unwrap().is_none());
        assert!(store.get(Uuid::now_v7(), owner).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn mock_workspace_rename_updates_only_owner_and_keeps_created_at() {
        let store = MockWorkspaceStore::default();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let created_at = Utc::now() - Duration::seconds(60);
        let rec = workspace(owner, "original", created_at);
        store
            .create(rec.clone(), vec![resource(rec.id, "/work/a", 0)])
            .await
            .unwrap();

        assert!(store
            .rename(rec.id, other, "hijacked")
            .await
            .unwrap()
            .is_none());
        let stored = store.get(rec.id, owner).await.unwrap().unwrap().0;
        assert_eq!(stored.title, "original");

        let renamed = store
            .rename(rec.id, owner, "renamed")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(renamed.title, "renamed");
        assert_eq!(renamed.created_at, created_at);
        assert!(renamed.updated_at >= created_at);
        assert_eq!(store.get(rec.id, owner).await.unwrap().unwrap().0, renamed);

        assert!(store
            .rename(Uuid::now_v7(), owner, "missing")
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn mock_workspace_set_resources_replaces_ordered_list_main_first() {
        let store = MockWorkspaceStore::default();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let rec = workspace(owner, "proj", Utc::now() - Duration::seconds(30));
        store
            .create(
                rec.clone(),
                vec![
                    resource(rec.id, "/work/a", 0),
                    resource(rec.id, "/work/b", 1),
                ],
            )
            .await
            .unwrap();

        let replacement = vec![
            resource(rec.id, "/work/c", 5),
            resource(rec.id, "/work/a", 5),
            resource(rec.id, "/work/d", 5),
        ];
        assert!(store
            .set_resources(rec.id, other, replacement.clone())
            .await
            .unwrap()
            .is_none());
        assert_eq!(
            store.get(rec.id, owner).await.unwrap().unwrap().1.len(),
            2,
            "non-owner replacement must not write"
        );

        let (updated, resources) = store
            .set_resources(rec.id, owner, replacement)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(updated.id, rec.id);
        assert_eq!(updated.created_at, rec.created_at);
        assert!(updated.updated_at >= rec.created_at);
        assert_eq!(
            resources
                .iter()
                .map(|r| r.path.as_str())
                .collect::<Vec<_>>(),
            vec!["/work/c", "/work/a", "/work/d"]
        );
        assert_eq!(
            resources.iter().map(|r| r.position).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert_eq!(
            resources.iter().map(|r| r.is_main).collect::<Vec<_>>(),
            vec![true, false, false]
        );
        assert!(resources.iter().all(|r| r.workspace_id == rec.id));
        assert_eq!(
            store.get(rec.id, owner).await.unwrap().unwrap().1,
            resources
        );

        assert!(store
            .set_resources(
                Uuid::now_v7(),
                owner,
                vec![resource(Uuid::now_v7(), "/x", 0)]
            )
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn mock_workspace_delete_is_idempotent_and_owner_scoped() {
        let store = MockWorkspaceStore::default();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let rec = workspace(owner, "proj", Utc::now());
        store
            .create(rec.clone(), vec![resource(rec.id, "/work/a", 0)])
            .await
            .unwrap();

        assert!(!store.delete(rec.id, other).await.unwrap());
        assert!(store.get(rec.id, owner).await.unwrap().is_some());

        assert!(store.delete(rec.id, owner).await.unwrap());
        assert!(store.get(rec.id, owner).await.unwrap().is_none());
        assert!(store.list(owner).await.unwrap().is_empty());
        assert!(!store.delete(rec.id, owner).await.unwrap());
        assert!(!store.delete(Uuid::now_v7(), owner).await.unwrap());
    }
}
