//! Read-only git changes/diff browser over a workspace's main root (S14).
#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::module_name_repetitions
)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{WorkspaceResourceRecord, WorkspaceStore};

use super::confine::{confine_base, confine_path};
use super::errors::{
    bad_request, git_timeout, git_unavailable, not_a_git_repo, workspace_not_found,
};
use super::git::{self, GitError};
use super::types::{WorkspaceChangeDiff, WorkspaceChangeFile, WorkspaceChanges};

pub(crate) const FILE_COUNT_CAP: usize = 2000;

/// One porcelain status entry (path is the new side for a rename/copy).
struct StatusEntry {
    x: char,
    y: char,
    path: String,
}

/// One `--numstat` entry.
struct Numstat {
    adds: Option<u64>,
    dels: Option<u64>,
    binary: bool,
}

pub struct WorkspaceChangeService {
    store: Arc<dyn WorkspaceStore>,
}

impl WorkspaceChangeService {
    #[must_use]
    pub fn new(store: Arc<dyn WorkspaceStore>) -> Self {
        Self { store }
    }

    pub async fn changes(
        &self,
        id: Uuid,
        user_id: Uuid,
        base: Option<String>,
        include_untracked: bool,
    ) -> Result<WorkspaceChanges, ServerError> {
        let root = self.main_root(id, user_id).await?;
        let root_display = root.to_string_lossy().into_owned();

        if !self.is_git(&root).await? {
            return Ok(WorkspaceChanges {
                git: false,
                root: root_display,
                branch: None,
                head: None,
                base,
                files: Vec::new(),
                truncated: false,
            });
        }

        let (branch, head) = self.head_info(&root).await;
        let status = self
            .git_ok(&root, &["status", "--porcelain=v1", "-z"])
            .await?;
        let numstat = self
            .git_ok(&root, &["diff", "--numstat", "-z", "HEAD"])
            .await?;
        let numstats = parse_numstat(&numstat.stdout);

        let mut files = Vec::new();
        let mut truncated = status.truncated || numstat.truncated;
        for entry in parse_status(&status.stdout) {
            if entry.path.starts_with("..") || entry.path.split('/').any(|s| s == "..") {
                continue;
            }
            let (status, staged) = classify(entry.x, entry.y);
            if status == "untracked" && !include_untracked {
                continue;
            }
            if files.len() >= FILE_COUNT_CAP {
                truncated = true;
                break;
            }
            let num = numstats.get(&entry.path);
            files.push(WorkspaceChangeFile {
                path: entry.path,
                status: status.to_string(),
                staged,
                additions: num.and_then(|n| n.adds),
                deletions: num.and_then(|n| n.dels),
                binary: num.is_some_and(|n| n.binary),
            });
        }

        Ok(WorkspaceChanges {
            git: true,
            root: root_display,
            branch,
            head,
            base,
            files,
            truncated,
        })
    }

    pub async fn diff(
        &self,
        id: Uuid,
        user_id: Uuid,
        path: Option<String>,
        staged: bool,
        base: Option<String>,
    ) -> Result<WorkspaceChangeDiff, ServerError> {
        let raw = path
            .as_deref()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| bad_request("path is required"))?;
        confine_path(raw)?;
        let root = self.main_root(id, user_id).await?;

        match self
            .git(&root, &["rev-parse", "--is-inside-work-tree"])
            .await
        {
            Ok(result) if result.code == Some(0) => {}
            Ok(_) | Err(GitError::NotARepo) => return Err(not_a_git_repo()),
            Err(GitError::Timeout) => return Err(git_timeout()),
            Err(GitError::Spawn) => return Err(git_unavailable()),
        }

        if let Some(base) = base.as_deref() {
            confine_base(base)?;
            let verify = format!("{base}^{{commit}}");
            match self
                .git(&root, &["rev-parse", "--verify", "--quiet", &verify])
                .await
            {
                Ok(result) if result.code == Some(0) => {}
                _ => return Err(bad_request("base is not a known revision")),
            }
        }

        let mut args: Vec<&str> = vec!["diff", "--no-color"];
        if staged {
            args.push("--cached");
        }
        if let Some(base) = base.as_deref() {
            args.push(base);
        }
        args.push("--");
        args.push(raw);

        let result = match self.git(&root, &args).await {
            Ok(result) => result,
            Err(GitError::NotARepo) => return Err(not_a_git_repo()),
            Err(GitError::Timeout) => return Err(git_timeout()),
            Err(GitError::Spawn) => return Err(git_unavailable()),
        };

        let text = String::from_utf8_lossy(&result.stdout).into_owned();
        let binary = is_binary_diff(&text);
        Ok(WorkspaceChangeDiff {
            path: raw.to_string(),
            diff: if binary { String::new() } else { text },
            binary,
            truncated: result.truncated,
        })
    }

    async fn main_root(&self, id: Uuid, user_id: Uuid) -> Result<PathBuf, ServerError> {
        let (_, resources) = self
            .store
            .get(id, user_id)
            .await?
            .ok_or_else(workspace_not_found)?;
        roots(&resources)
            .await
            .into_iter()
            .next()
            .ok_or_else(workspace_not_found)
    }

    async fn is_git(&self, root: &Path) -> Result<bool, ServerError> {
        match self
            .git(root, &["rev-parse", "--is-inside-work-tree"])
            .await
        {
            Ok(result) => Ok(result.code == Some(0)),
            Err(GitError::NotARepo) => Ok(false),
            Err(GitError::Timeout) => Err(git_timeout()),
            Err(GitError::Spawn) => Err(git_unavailable()),
        }
    }

    async fn head_info(&self, root: &Path) -> (Option<String>, Option<String>) {
        let branch = match self.git(root, &["rev-parse", "--abbrev-ref", "HEAD"]).await {
            Ok(result) if result.code == Some(0) => Some(trim_line(&result.stdout)),
            _ => None,
        };
        let head = match self.git(root, &["rev-parse", "HEAD"]).await {
            Ok(result) if result.code == Some(0) => Some(trim_line(&result.stdout)),
            _ => None,
        };
        (branch, head)
    }

    async fn git(&self, root: &Path, args: &[&str]) -> Result<git::RunResult, GitError> {
        git::run(root, args).await
    }

    async fn git_ok(&self, root: &Path, args: &[&str]) -> Result<git::RunResult, ServerError> {
        match self.git(root, args).await {
            Ok(result) => Ok(result),
            Err(GitError::NotARepo) => Err(not_a_git_repo()),
            Err(GitError::Timeout) => Err(git_timeout()),
            Err(GitError::Spawn) => Err(git_unavailable()),
        }
    }
}

/// Map a porcelain XY pair to a stable status plus a staged flag.
fn classify(x: char, y: char) -> (&'static str, bool) {
    if x == '?' && y == '?' {
        return ("untracked", false);
    }
    let conflict = x == 'U' || y == 'U' || (x == 'A' && y == 'A') || (x == 'D' && y == 'D');
    if conflict {
        return ("conflicted", x != ' ');
    }
    if x == 'R' {
        return ("renamed", true);
    }
    if x == 'C' {
        return ("copied", true);
    }
    let primary = if y != ' ' && y != '?' { y } else { x };
    let status = match primary {
        'A' => "added",
        'D' => "deleted",
        _ => "modified",
    };
    (status, x != ' ' && x != '?')
}

/// Parse `git status --porcelain=v1 -z` into entries (renames consume their
/// following bare old-path field).
fn parse_status(stdout: &[u8]) -> Vec<StatusEntry> {
    let mut entries = Vec::new();
    let mut fields = stdout.split(|b| *b == 0);
    while let Some(field) = fields.next() {
        if field.len() < 3 || field[2] != b' ' {
            continue;
        }
        let x = field[0] as char;
        let y = field[1] as char;
        let path = String::from_utf8_lossy(&field[3..]).into_owned();
        if x == 'R' || x == 'C' {
            let _old = fields.next();
        }
        entries.push(StatusEntry { x, y, path });
    }
    entries
}

/// Parse `git diff --numstat -z` into a path-keyed map (renames use the
/// two-field `old\0new\0` encoding; binary files report `-`).
fn parse_numstat(stdout: &[u8]) -> HashMap<String, Numstat> {
    let mut map = HashMap::new();
    let mut fields = stdout.split(|b| *b == 0);
    while let Some(field) = fields.next() {
        if field.is_empty() {
            continue;
        }
        let mut parts = field.splitn(3, |b| *b == b'\t');
        let adds_raw = parts.next().unwrap_or(b"");
        let dels_raw = parts.next().unwrap_or(b"");
        let path_raw = parts.next().unwrap_or(b"");
        if adds_raw.is_empty() && dels_raw.is_empty() && path_raw.is_empty() {
            continue;
        }
        let binary = adds_raw == b"-" || dels_raw == b"-";
        let adds = if binary { None } else { parse_u64(adds_raw) };
        let dels = if binary { None } else { parse_u64(dels_raw) };
        if path_raw.is_empty() {
            let _old = fields.next();
            if let Some(new) = fields.next() {
                let path = String::from_utf8_lossy(new).into_owned();
                map.insert(path, Numstat { adds, dels, binary });
            }
            continue;
        }
        let path = String::from_utf8_lossy(path_raw).into_owned();
        map.insert(path, Numstat { adds, dels, binary });
    }
    map
}

fn parse_u64(raw: &[u8]) -> Option<u64> {
    std::str::from_utf8(raw).ok()?.trim().parse().ok()
}

fn is_binary_diff(diff: &str) -> bool {
    diff.contains("Binary files ") || diff.contains("GIT binary patch")
}

fn trim_line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}

async fn roots(resources: &[WorkspaceResourceRecord]) -> Vec<PathBuf> {
    let mut sorted = resources.to_vec();
    sorted.sort_by_key(|resource| resource.position);
    let mut out = Vec::new();
    for resource in &sorted {
        if let Ok(canonical) = tokio::fs::canonicalize(&resource.path).await {
            if !out.contains(&canonical) {
                out.push(canonical);
            }
        }
    }
    out
}
