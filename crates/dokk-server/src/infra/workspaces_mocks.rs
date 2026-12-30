#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::workspaces::SessionAttachOutcome;
use crate::store::{WorkspaceRecord, WorkspaceResourceRecord, WorkspaceStore};

#[derive(Debug, Clone)]
struct StoredWorkspace {
    record: WorkspaceRecord,
    resources: Vec<WorkspaceResourceRecord>,
    session_ids: Vec<Uuid>,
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
                session_ids: Vec::new(),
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

    async fn list_session_ids(&self, workspace_id: Uuid) -> Result<Vec<Uuid>, ServerError> {
        Ok(self
            .workspaces
            .lock()
            .unwrap()
            .get(&workspace_id)
            .map(|w| w.session_ids.clone())
            .unwrap_or_default())
    }

    async fn attach_session(
        &self,
        workspace_id: Uuid,
        session_id: Uuid,
    ) -> Result<SessionAttachOutcome, ServerError> {
        let mut workspaces = self.workspaces.lock().unwrap();
        let owner = workspaces
            .values()
            .find(|w| w.record.id != workspace_id && w.session_ids.contains(&session_id))
            .map(|w| w.record.id);
        if let Some(owner) = owner {
            return Ok(SessionAttachOutcome::OwnedElsewhere(owner));
        }
        let Some(target) = workspaces.get_mut(&workspace_id) else {
            return Err(ServerError::NotFound("workspace not found".into()));
        };
        if !target.session_ids.contains(&session_id) {
            target.session_ids.insert(0, session_id);
            target.record.updated_at = Utc::now();
        }
        Ok(SessionAttachOutcome::Attached)
    }

    async fn detach_session(
        &self,
        workspace_id: Uuid,
        session_id: Uuid,
    ) -> Result<bool, ServerError> {
        let mut workspaces = self.workspaces.lock().unwrap();
        let Some(target) = workspaces.get_mut(&workspace_id) else {
            return Ok(false);
        };
        let before = target.session_ids.len();
        target.session_ids.retain(|id| *id != session_id);
        let removed = target.session_ids.len() < before;
        if removed {
            target.record.updated_at = Utc::now();
        }
        Ok(removed)
    }
}
