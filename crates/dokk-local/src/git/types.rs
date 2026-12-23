/// How a file differs from `HEAD` (worktree truth, staged changes folded in).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileState {
    Modified,
    Added,
    Deleted,
    Untracked,
    Renamed,
    Conflicted,
}

/// One changed file relative to `HEAD`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStatus {
    pub path: String,
    pub state: FileState,
}

/// One commit as shown by a bounded `git log`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitInfo {
    pub sha: String,
    pub author: String,
    pub message: String,
    pub unix_seconds: i64,
}

/// One local branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchInfo {
    pub name: String,
    pub is_head: bool,
    pub sha: String,
}

/// Read-only browser over one local repository, backed by `gix`.
#[derive(Debug)]
pub struct RepoBrowser {
    pub(in crate::git) repo: gix::Repository,
}
