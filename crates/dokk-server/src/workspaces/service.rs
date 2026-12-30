//! Workspace domain logic: create-or-resolve by main directory, ordered
//! resources, owner-scoped session accounting, and access. The filesystem
//! `realpath`/directory checks live in the Mac-local `dokk-local` lane; this
//! service validates path spelling only.
#![allow(missing_docs, clippy::missing_errors_doc, clippy::too_many_arguments)]

use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::workspaces::SessionAttachOutcome;
use crate::store::{
    ChatRecord, ChatStore, WorkspaceRecord, WorkspaceResourceRecord, WorkspaceStore,
};

use super::types::{
    environment_view, session_environment, workspace_view, CreateWorkspaceResponse,
    EnvironmentResource, EnvironmentView, SessionEnvironmentView, WorkspaceView, DIR_RESOURCE_KIND,
};

pub struct WorkspaceService {
    store: Arc<dyn WorkspaceStore>,
    chats: Arc<dyn ChatStore>,
}

impl WorkspaceService {
    #[must_use]
    pub fn new(store: Arc<dyn WorkspaceStore>, chats: Arc<dyn ChatStore>) -> Self {
        Self { store, chats }
    }

    pub async fn list(&self, user_id: Uuid) -> Result<Vec<WorkspaceView>, ServerError> {
        let rows = self.store.list(user_id).await?;
        let mut views = Vec::with_capacity(rows.len());
        for (record, resources) in &rows {
            views.push(self.view_with_sessions(record, resources, user_id).await?);
        }
        Ok(views)
    }

    pub async fn get(&self, id: Uuid, user_id: Uuid) -> Result<WorkspaceView, ServerError> {
        let (record, resources) = self.find(id, user_id).await?;
        self.view_with_sessions(&record, &resources, user_id).await
    }

    /// Create a workspace for an existing directory, or resolve the first
    /// existing workspace in registry order whose main directory matches.
    pub async fn create(
        &self,
        user_id: Uuid,
        path: &str,
    ) -> Result<CreateWorkspaceResponse, ServerError> {
        let path = normalize_dir_path(path)?;
        let existing = self.store.list(user_id).await?;
        if let Some((record, resources)) = existing
            .into_iter()
            .find(|(_, resources)| resources.first().is_some_and(|r| r.path == path))
        {
            return Ok(CreateWorkspaceResponse {
                workspace: self
                    .view_with_sessions(&record, &resources, user_id)
                    .await?,
                created: false,
            });
        }
        let now = Utc::now();
        let record = WorkspaceRecord {
            id: Uuid::now_v7(),
            user_id,
            title: title_from_path(&path),
            created_at: now,
            updated_at: now,
        };
        let resources = build_resources(record.id, &[path]);
        let (record, resources) = self.store.create(record, resources).await?;
        Ok(CreateWorkspaceResponse {
            workspace: workspace_view(&record, &resources, &[]),
            created: true,
        })
    }

    pub async fn rename(
        &self,
        id: Uuid,
        user_id: Uuid,
        title: &str,
    ) -> Result<WorkspaceView, ServerError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(ServerError::InvalidRequest(
                "title must not be blank".into(),
            ));
        }
        let (record, resources) = self.find(id, user_id).await?;
        if record.title == title {
            return self.view_with_sessions(&record, &resources, user_id).await;
        }
        let updated = self
            .store
            .rename(id, user_id, title)
            .await?
            .ok_or_else(not_found)?;
        self.view_with_sessions(&updated, &resources, user_id).await
    }

    pub async fn delete(&self, id: Uuid, user_id: Uuid) -> Result<bool, ServerError> {
        if self.store.delete(id, user_id).await? {
            Ok(true)
        } else {
            Err(not_found())
        }
    }

    /// Replace the default environment's ordered directories; first is main.
    pub async fn set_resources(
        &self,
        id: Uuid,
        user_id: Uuid,
        resources: &[EnvironmentResource],
    ) -> Result<EnvironmentView, ServerError> {
        if resources.is_empty() {
            return Err(ServerError::InvalidRequest(
                "at least one directory is required".into(),
            ));
        }
        let (_, existing) = self.find(id, user_id).await?;
        let mut paths: Vec<String> = Vec::with_capacity(resources.len());
        for resource in resources {
            if resource.kind != DIR_RESOURCE_KIND {
                return Err(ServerError::InvalidRequest(format!(
                    "unsupported resource kind: {}",
                    resource.kind
                )));
            }
            let path = normalize_dir_path(&resource.path)?;
            // A directory the record already stores keeps its stored spelling.
            let resolved = existing
                .iter()
                .find(|r| r.path == path)
                .map_or(path, |r| r.path.clone());
            if paths.contains(&resolved) {
                return Err(ServerError::InvalidRequest(format!(
                    "duplicate directory: {resolved}"
                )));
            }
            paths.push(resolved);
        }
        let records = build_resources(id, &paths);
        let (updated, stored) = self
            .store
            .set_resources(id, user_id, records)
            .await?
            .ok_or_else(not_found)?;
        Ok(environment_view(&updated, &stored))
    }

    /// Sessions accounted to an owned workspace, newest attachment first.
    pub async fn list_sessions(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Vec<SessionEnvironmentView>, ServerError> {
        let (record, resources) = self.find(id, user_id).await?;
        self.sessions_for(&record, &resources, user_id).await
    }

    /// Account a session to a workspace; a session already accounted elsewhere conflicts.
    pub async fn attach_session(
        &self,
        id: Uuid,
        user_id: Uuid,
        session_id: Uuid,
    ) -> Result<SessionEnvironmentView, ServerError> {
        let (record, resources) = self.find(id, user_id).await?;
        let chat = self.owned_session(session_id, user_id).await?;
        match self.store.attach_session(id, session_id).await? {
            SessionAttachOutcome::Attached => Ok(session_environment(&record, &resources, &chat)),
            SessionAttachOutcome::OwnedElsewhere(owner) => Err(ServerError::Conflict(format!(
                "session is already accounted by workspace {owner}"
            ))),
        }
    }

    /// Remove a session from a workspace's account; false when it was not accounted.
    pub async fn detach_session(
        &self,
        id: Uuid,
        user_id: Uuid,
        session_id: Uuid,
    ) -> Result<bool, ServerError> {
        self.find(id, user_id).await?;
        let _ = self.owned_session(session_id, user_id).await?;
        self.store.detach_session(id, session_id).await
    }

    async fn owned_session(
        &self,
        session_id: Uuid,
        user_id: Uuid,
    ) -> Result<ChatRecord, ServerError> {
        self.chats
            .get_chat(session_id)
            .await?
            .filter(|chat| chat.user_id == user_id)
            .ok_or_else(|| ServerError::NotFound("session not found".into()))
    }

    async fn view_with_sessions(
        &self,
        record: &WorkspaceRecord,
        resources: &[WorkspaceResourceRecord],
        user_id: Uuid,
    ) -> Result<WorkspaceView, ServerError> {
        let session_ids: Vec<Uuid> = self
            .sessions_for(record, resources, user_id)
            .await?
            .iter()
            .map(|session| session.session_id)
            .collect();
        Ok(workspace_view(record, resources, &session_ids))
    }

    async fn sessions_for(
        &self,
        record: &WorkspaceRecord,
        resources: &[WorkspaceResourceRecord],
        user_id: Uuid,
    ) -> Result<Vec<SessionEnvironmentView>, ServerError> {
        let ids = self.store.list_session_ids(record.id).await?;
        let mut sessions = Vec::with_capacity(ids.len());
        for session_id in ids {
            if let Some(chat) = self.chats.get_chat(session_id).await? {
                if chat.user_id == user_id {
                    sessions.push(session_environment(record, resources, &chat));
                }
            }
        }
        Ok(sessions)
    }

    async fn find(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<(WorkspaceRecord, Vec<WorkspaceResourceRecord>), ServerError> {
        self.store.get(id, user_id).await?.ok_or_else(not_found)
    }
}

fn not_found() -> ServerError {
    ServerError::NotFound("workspace not found".into())
}

fn normalize_dir_path(raw: &str) -> Result<String, ServerError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ServerError::InvalidRequest("path must not be blank".into()));
    }
    if !trimmed.starts_with('/') {
        return Err(ServerError::InvalidRequest(
            "path must be fully qualified".into(),
        ));
    }
    if trimmed.contains('\0') {
        return Err(ServerError::InvalidRequest(
            "path contains a NUL byte".into(),
        ));
    }
    let mut out = String::with_capacity(trimmed.len());
    let mut previous_slash = false;
    for ch in trimmed.chars() {
        if ch == '/' {
            if previous_slash {
                continue;
            }
            previous_slash = true;
        } else {
            previous_slash = false;
        }
        out.push(ch);
    }
    while out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    Ok(out)
}

fn title_from_path(path: &str) -> String {
    if path == "/" {
        return "/".to_string();
    }
    path.rsplit('/')
        .next()
        .filter(|segment| !segment.is_empty())
        .unwrap_or("/")
        .to_string()
}

fn build_resources(workspace_id: Uuid, paths: &[String]) -> Vec<WorkspaceResourceRecord> {
    paths
        .iter()
        .enumerate()
        .map(|(idx, path)| WorkspaceResourceRecord {
            id: Uuid::now_v7(),
            workspace_id,
            path: path.clone(),
            is_main: idx == 0,
            position: i32::try_from(idx).unwrap_or(i32::MAX),
        })
        .collect()
}
