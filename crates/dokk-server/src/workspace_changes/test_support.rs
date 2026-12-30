//! Shared temp-dir + git fixtures for the workspace-changes flow tests.
#![allow(missing_docs)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use crate::error::ServerError;
use crate::infra::MockWorkspaceStore;
use crate::store::{WorkspaceRecord, WorkspaceResourceRecord, WorkspaceStore};

use super::service::WorkspaceChangeService;

pub(super) struct TempDir(PathBuf);

impl TempDir {
    pub(super) fn new() -> Self {
        let path = std::env::temp_dir().join(format!("dokk-wc-{}", Uuid::now_v7().simple()));
        std::fs::create_dir_all(&path).unwrap();
        Self(std::fs::canonicalize(&path).unwrap())
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) struct Fixture {
    pub(super) service: WorkspaceChangeService,
    pub(super) user: Uuid,
    pub(super) workspace: Uuid,
}

pub(super) async fn fixture(resources: &[&Path]) -> Fixture {
    let store = Arc::new(MockWorkspaceStore::default());
    let user = Uuid::now_v7();
    let workspace = Uuid::now_v7();
    let now = Utc::now();
    let records = resources
        .iter()
        .enumerate()
        .map(|(index, path)| WorkspaceResourceRecord {
            id: Uuid::now_v7(),
            workspace_id: workspace,
            path: path.to_string_lossy().into_owned(),
            is_main: index == 0,
            position: i32::try_from(index).unwrap(),
        })
        .collect();
    store
        .create(
            WorkspaceRecord {
                id: workspace,
                user_id: user,
                title: "fixture".into(),
                created_at: now,
                updated_at: now,
            },
            records,
        )
        .await
        .unwrap();
    Fixture {
        service: WorkspaceChangeService::new(store),
        user,
        workspace,
    }
}

pub(super) fn write(dir: &Path, relative: &str, content: &[u8]) -> PathBuf {
    let target = dir.join(relative);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&target, content).unwrap();
    target
}

pub(super) fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

pub(super) fn git_init(dir: &Path) {
    git(dir, &["init", "-q"]);
    git(dir, &["config", "user.email", "test@example.com"]);
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
}

pub(super) fn error_code<T>(result: &Result<T, ServerError>) -> String {
    let Err(err) = result else {
        panic!("expected an error");
    };
    let message = match err {
        ServerError::NotFound(message)
        | ServerError::InvalidRequest(message)
        | ServerError::Forbidden(message)
        | ServerError::Conflict(message)
        | ServerError::Unauthorized(message)
        | ServerError::Downstream(message) => message.clone(),
        ServerError::Database(_) | ServerError::Internal(_) => "internal error".into(),
    };
    message.split(':').next().unwrap_or("").to_string()
}
