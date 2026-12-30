//! HTTP request/response DTOs for the workspaces surface.
#![allow(missing_docs)]

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::store::{ChatRecord, WorkspaceRecord, WorkspaceResourceRecord};

/// Kind discriminant for an environment resource; directories are the only kind.
pub const DIR_RESOURCE_KIND: &str = "dir";

#[derive(Debug, Clone, Deserialize)]
pub struct CreateWorkspaceRequest {
    pub path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWorkspaceResponse {
    pub workspace: WorkspaceView,
    pub created: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RenameWorkspaceRequest {
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EnvironmentResource {
    pub kind: String,
    pub path: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReplaceWorkspaceResourcesRequest {
    pub resources: Vec<EnvironmentResource>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentView {
    pub id: Uuid,
    pub resources: Vec<EnvironmentResource>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceView {
    pub id: Uuid,
    pub title: String,
    pub default_environment_id: Uuid,
    pub environment: EnvironmentView,
    pub path: String,
    pub session_ids: Vec<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SessionEnvironmentView {
    pub session_id: Uuid,
    pub environment_id: Option<Uuid>,
    pub main_directory: String,
    pub directories: Vec<String>,
    /// Unix epoch milliseconds (session header `createdAt`).
    pub created_at: i64,
}

#[must_use]
pub fn environment_view(
    record: &WorkspaceRecord,
    resources: &[WorkspaceResourceRecord],
) -> EnvironmentView {
    EnvironmentView {
        id: record.id,
        resources: resources
            .iter()
            .map(|resource| EnvironmentResource {
                kind: DIR_RESOURCE_KIND.to_string(),
                path: resource.path.clone(),
            })
            .collect(),
        created_at: record.created_at,
        updated_at: record.updated_at,
    }
}

#[must_use]
pub fn workspace_view(
    record: &WorkspaceRecord,
    resources: &[WorkspaceResourceRecord],
    session_ids: &[Uuid],
) -> WorkspaceView {
    let environment = environment_view(record, resources);
    let path = resources
        .first()
        .map(|resource| resource.path.clone())
        .unwrap_or_default();
    WorkspaceView {
        id: record.id,
        title: record.title.clone(),
        default_environment_id: record.id,
        environment,
        path,
        session_ids: session_ids.to_vec(),
        created_at: record.created_at,
        updated_at: record.updated_at,
    }
}

#[must_use]
pub fn session_environment(
    record: &WorkspaceRecord,
    resources: &[WorkspaceResourceRecord],
    chat: &ChatRecord,
) -> SessionEnvironmentView {
    let main_directory = resources
        .first()
        .map(|resource| resource.path.clone())
        .unwrap_or_default();
    let directories = usable_other_directories(&main_directory, resources);
    SessionEnvironmentView {
        session_id: chat.id,
        environment_id: Some(record.id),
        main_directory,
        directories,
        created_at: chat.created_at.timestamp_millis(),
    }
}

fn within(root: &str, path: &str) -> bool {
    if root == "/" {
        return path.starts_with('/');
    }
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Lexical projection of DSH `usableDirectories` (filesystem checks belong to `dokk-local`).
fn usable_other_directories(
    main_directory: &str,
    resources: &[WorkspaceResourceRecord],
) -> Vec<String> {
    let mut candidates: Vec<&str> = Vec::new();
    for resource in resources {
        let path = resource.path.as_str();
        if within(main_directory, path) || candidates.contains(&path) {
            continue;
        }
        candidates.push(path);
    }
    candidates
        .iter()
        .copied()
        .filter(|root| {
            !candidates
                .iter()
                .copied()
                .any(|other| other != *root && within(other, root))
        })
        .map(str::to_string)
        .collect()
}
