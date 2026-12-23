//! Local git repo browser: status / diff / log / branches via `gix` — the
//! pure-Rust git implementation. The git binary is never shelled out to (in
//! library code; only tests may use it to build fixtures).
//!
//! Pinned to **gix 0.73**; notable API facts for this version (documented
//! because gix churns fast and this module relies on them):
//!
//! * `Repository::status(progress)` returns a [`gix::status::Platform`]
//!   builder; there is no `into_index_and_untracked` (that was ≤0.6x).
//!   `Platform::into_iter(patterns)` yields `gix::status::Item` — either
//!   `IndexWorktree(..)` (index↔worktree incl. untracked) or `TreeIndex(..)`
//!   (HEAD-tree↔index, i.e. staged changes).
//! * Tree lookups use the inherent `Tree::lookup_entry_by_path`; there is no
//!   `prelude::Tree` trait in 0.73.
//! * Blob bytes are the public field `blob.data` (there is no `blob.value()`).
//! * `Commit::ancestors()` returns a *platform*; call `.all()` for the
//!   iterator yielding `Result<Info, _>` in log order (topological /
//!   commit-time; linear histories come out strictly newest-first).
//! * An unborn `HEAD` is detected via `Repository::head_tree_id_or_empty()`,
//!   which substitutes gix's own empty-tree hash.
//!
//! [`diff_worktree`](RepoBrowser::diff_worktree) renders unified diffs with
//! the `similar` crate (line mode): gix 0.73's blob-diff pipeline emits git's
//! internal delta format rather than plain unified text, so feeding `HEAD
//! blob vs worktree file` through `similar` is both simpler and produces the
//! exact `git diff`-style output callers expect.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Component, Path};

use gix::bstr::{BStr, ByteSlice};
use gix::objs::tree::EntryKind;
use gix::status::index_worktree::iter::Summary;
use similar::TextDiff;

use crate::error::LocalError;

/// How a file differs from `HEAD` (worktree truth, staged changes folded in).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileState {
    /// Tracked content (or mode/type) changed in the worktree, or changed in
    /// the index only (staged).
    Modified,
    /// New file added to the index (does not exist in `HEAD`).
    Added,
    /// File present in `HEAD`/index but deleted.
    Deleted,
    /// File in the worktree that is neither tracked nor in `HEAD`.
    Untracked,
    /// Rename/copy detected.
    Renamed,
    /// Unmerged path (conflict).
    Conflicted,
}

/// One changed file relative to `HEAD`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStatus {
    /// Repository-relative path, `/`-separated, lossy-UTF-8.
    pub path: String,
    /// Change classification.
    pub state: FileState,
}

/// One commit as shown by a bounded `git log`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitInfo {
    /// Commit object id, lowercase hex.
    pub sha: String,
    /// Author name (trimmed; `"unknown"` if the commit cannot be decoded).
    pub author: String,
    /// First line (title) of the commit message.
    pub message: String,
    /// Author timestamp as Unix seconds (0 if unparseable).
    pub unix_seconds: i64,
}

/// One local branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchInfo {
    /// Short branch name (`refs/heads/` stripped).
    pub name: String,
    /// `true` if `HEAD` currently points at this branch (`false` while
    /// detached — then no branch is head).
    pub is_head: bool,
    /// Commit id the branch points to, lowercase hex.
    pub sha: String,
}

/// Read-only browser over one local repository, backed by `gix`.
///
/// `gix::Repository` is refcounted and thread-safe for reads, so browsers are
/// cheap to construct per request.
#[derive(Debug)]
pub struct RepoBrowser {
    repo: gix::Repository,
}

impl RepoBrowser {
    /// Open the repository at `path` (the work-tree or its `.git` directory;
    /// use `gix::discover` upstream if parent search is needed).
    ///
    /// # Errors
    ///
    /// [`LocalError::Git`] if `path` is not (inside) a git repository.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, LocalError> {
        let repo = gix::open(path.as_ref()).map_err(LocalError::git)?;
        Ok(Self { repo })
    }

    /// The underlying `gix` repository (escape hatch for callers that need
    /// plumbing beyond this browser).
    #[must_use]
    pub fn repository(&self) -> &gix::Repository {
        &self.repo
    }

    /// The repository's working directory, if it is a non-bare repo.
    #[must_use]
    pub fn work_dir(&self) -> Option<&Path> {
        self.repo.workdir()
    }

    /// Changed files vs `HEAD`, sorted by path.
    ///
    /// Both staged (HEAD-tree↔index) and unstaged (index↔worktree incl.
    /// untracked) changes are reported, folded to one entry per path: the
    /// worktree-side state wins, except that a staged *addition* that was
    /// further edited on disk stays `Added` (it does not exist in `HEAD`).
    /// With gix's default `parallel` feature the underlying stream is
    /// unordered, hence the final sort.
    ///
    /// # Errors
    ///
    /// [`LocalError::Git`] if the status scan fails (e.g. unreadable index).
    pub fn status(&self) -> Result<Vec<FileStatus>, LocalError> {
        let platform = self
            .repo
            .status(gix::progress::Discard)
            .map_err(LocalError::git)?;
        let iter = platform
            .untracked_files(gix::status::UntrackedFiles::Files)
            .into_iter(Vec::new())
            .map_err(LocalError::git)?;

        let mut staged: HashMap<String, FileState> = HashMap::new();
        let mut worktree: HashMap<String, FileState> = HashMap::new();
        for item in iter {
            match item.map_err(LocalError::git)? {
                gix::status::Item::IndexWorktree(entry) => {
                    let Some(summary) = entry.summary() else {
                        continue; // index-stat refresh only / ignored noise
                    };
                    let state = match summary {
                        Summary::Modified | Summary::TypeChange | Summary::IntentToAdd => {
                            FileState::Modified
                        }
                        Summary::Removed => FileState::Deleted,
                        Summary::Added => FileState::Untracked,
                        Summary::Renamed | Summary::Copied => FileState::Renamed,
                        Summary::Conflict => FileState::Conflicted,
                    };
                    worktree.insert(path_to_string(entry.rela_path()), state);
                }
                gix::status::Item::TreeIndex(change) => {
                    let path = path_to_string(change.location());
                    let state = match change {
                        gix::diff::index::Change::Addition { .. } => FileState::Added,
                        gix::diff::index::Change::Deletion { .. } => FileState::Deleted,
                        gix::diff::index::Change::Modification { .. } => FileState::Modified,
                        gix::diff::index::Change::Rewrite { .. } => FileState::Renamed,
                    };
                    staged.insert(path, state);
                }
            }
        }

        let mut merged = staged;
        for (path, ws) in worktree {
            // A staged new file edited further is still "new vs HEAD";
            // conflicts and deletions on disk always win.
            let keep_staged_added = matches!(merged.get(&path), Some(FileState::Added))
                && !matches!(ws, FileState::Conflicted | FileState::Deleted);
            if !keep_staged_added {
                merged.insert(path, ws);
            }
        }
        let mut out: Vec<FileStatus> = merged
            .into_iter()
            .map(|(path, state)| FileStatus { path, state })
            .collect();
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    /// Unified text diff of the worktree against `HEAD` — for a single file
    /// (exact repo-relative path) or for every changed file.
    ///
    /// Output is `git diff`-style: a `diff --git` line per file, `---`/`+++`
    /// headers (`/dev/null` for creations/deletions), then 3-context hunks
    /// from the `similar` line differ. Binary files (NUL in the bytes on
    /// either side) emit a one-line marker instead of hunks.
    ///
    /// # Errors
    ///
    /// [`LocalError::Git`] on object-database failures, when the repository is
    /// bare, or when `path` is not a plain repository-relative path (absolute
    /// or containing `..`); [`LocalError::Io`] on worktree read errors.
    pub fn diff_worktree(&self, path: Option<&str>) -> Result<String, LocalError> {
        let work_dir = self.repo.workdir().ok_or_else(|| {
            LocalError::git("repository has no working directory (bare repository)")
        })?;
        let paths: Vec<String> = match path {
            Some(p) => {
                validate_rel_path(p)?;
                vec![p.to_owned()]
            }
            None => self.status()?.into_iter().map(|f| f.path).collect(),
        };
        let head_tree = self.head_tree_or_empty()?;

        let mut out = String::new();
        for rel in &paths {
            let head_bytes = match head_tree {
                Some(id) => self.head_blob_bytes(id, rel)?,
                None => None,
            };
            let work_path = work_dir.join(rel);
            let work_bytes = if work_path.is_dir() {
                None
            } else {
                read_optional(&work_path)?
            };
            if head_bytes == work_bytes {
                continue; // mode-only change or no actual content difference
            }

            let a_label = if head_bytes.is_some() {
                format!("a/{rel}")
            } else {
                "/dev/null".to_owned()
            };
            let b_label = if work_bytes.is_some() {
                format!("b/{rel}")
            } else {
                "/dev/null".to_owned()
            };
            let _ = writeln!(out, "diff --git a/{rel} b/{rel}");

            let is_binary = head_bytes.as_deref().is_some_and(|b| b.contains(&0))
                || work_bytes.as_deref().is_some_and(|b| b.contains(&0));
            if is_binary {
                out.push_str("Binary files differ\n");
                continue;
            }

            let a = String::from_utf8_lossy(head_bytes.as_deref().unwrap_or_default());
            let b = String::from_utf8_lossy(work_bytes.as_deref().unwrap_or_default());
            let diff = TextDiff::from_lines(&a, &b);
            let _ = writeln!(out, "--- {a_label}");
            let _ = writeln!(out, "+++ {b_label}");
            out.push_str(
                &diff
                    .unified_diff()
                    .context_radius(3)
                    .header(&a_label, &b_label)
                    .to_string(),
            );
        }
        Ok(out)
    }

    /// Recent commits reachable from `HEAD`, newest first, at most `limit`.
    ///
    /// # Errors
    ///
    /// [`LocalError::Git`] when `HEAD` is unborn or a commit object cannot be
    /// read.
    pub fn log(&self, limit: usize) -> Result<Vec<CommitInfo>, LocalError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let head = self.repo.head_commit().map_err(LocalError::git)?;
        let walk = head.ancestors().all().map_err(LocalError::git)?;
        let mut out = Vec::with_capacity(limit.min(1024));
        for info in walk.take(limit) {
            let info = info.map_err(LocalError::git)?;
            let commit = info.object().map_err(LocalError::git)?;
            let author = commit.author().map_or_else(
                |_| "unknown".to_owned(),
                |sig| sig.name.to_str_lossy().into_owned(),
            );
            let unix_seconds = match commit.author() {
                Ok(sig) => sig.seconds(),
                Err(_) => commit.time().map_or(0, |t| t.seconds),
            };
            // `title` carries the trailing newline separating it from the
            // body; keep only the first line, trimmed.
            let message = commit
                .message()
                .map(|m| {
                    m.title
                        .lines()
                        .next()
                        .unwrap_or_default()
                        .trim()
                        .to_str_lossy()
                        .into_owned()
                })
                .unwrap_or_default();
            out.push(CommitInfo {
                sha: info.id.to_hex().to_string(),
                author,
                message,
                unix_seconds,
            });
        }
        Ok(out)
    }

    /// All local branches (`refs/heads/*`), sorted by short name.
    ///
    /// # Errors
    ///
    /// [`LocalError::Git`] when the reference store cannot be read.
    pub fn branches(&self) -> Result<Vec<BranchInfo>, LocalError> {
        let head_full = self.repo.head_name().map_err(LocalError::git)?;
        let head: Option<&BStr> = head_full.as_ref().map(gix::refs::FullName::as_bstr);
        let refs_platform = self.repo.references().map_err(LocalError::git)?;
        let iter = refs_platform.local_branches().map_err(LocalError::git)?;
        let mut out = Vec::new();
        for reference in iter {
            let reference = reference.map_err(LocalError::git)?;
            let name = reference.name();
            // Branch refs point directly at commits; skip exotic symbolic
            // targets rather than peel-resolving them here.
            let Some(id) = reference.try_id() else {
                continue;
            };
            out.push(BranchInfo {
                name: name.shorten().to_str_lossy().into_owned(),
                is_head: head == Some(name.as_bstr()),
                sha: id.detach().to_hex().to_string(),
            });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    /// `HEAD^{tree}` id, or `None` for an unborn `HEAD`.
    fn head_tree_or_empty(&self) -> Result<Option<gix::ObjectId>, LocalError> {
        let id = self
            .repo
            .head_tree_id_or_empty()
            .map_err(LocalError::git)?
            .detach();
        // `head_tree_id_or_empty` substitutes gix's empty-tree hash for an
        // unborn head, which means exactly "no file exists in HEAD".
        Ok(if id == self.repo.empty_tree().id {
            None
        } else {
            Some(id)
        })
    }

    /// Bytes of `path`'s blob inside the tree `tree_id`, or `None` when the
    /// path does not exist there (or is not a regular blob).
    fn head_blob_bytes(
        &self,
        tree_id: gix::ObjectId,
        path: &str,
    ) -> Result<Option<Vec<u8>>, LocalError> {
        let tree = self.repo.find_tree(tree_id).map_err(LocalError::git)?;
        let Some(entry) = tree.lookup_entry_by_path(path).map_err(LocalError::git)? else {
            return Ok(None);
        };
        if !matches!(
            entry.mode().kind(),
            EntryKind::Blob | EntryKind::BlobExecutable
        ) {
            return Ok(None); // symlink/submodule: out of scope for text diff
        }
        let blob = self
            .repo
            .find_blob(entry.object_id())
            .map_err(LocalError::git)?;
        // `gix::Blob` implements `Drop` (buffer recycling), so its `data`
        // cannot be moved out; one copy per diffed file is acceptable here.
        Ok(Some(blob.data.clone()))
    }
}

/// Lossy-UTF-8 rendering of a repository-relative path.
fn path_to_string(path: &BStr) -> String {
    path.to_str_lossy().into_owned()
}

/// Reject absolute paths and any `..`/root component so callers cannot make
/// the browser read outside the worktree.
fn validate_rel_path(path: &str) -> Result<(), LocalError> {
    let p = Path::new(path);
    if p.is_absolute()
        || p.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(LocalError::git(format!(
            "invalid repository-relative path: {path}"
        )));
    }
    Ok(())
}

/// `fs::read` with `NotFound` mapped to `None` (deleted worktree file).
fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, LocalError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err.into()),
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use std::process::Command;

    /// Git-driven fixture setup (tests only — the browser itself never shells
    /// out). Real `git` guarantees on-disk layouts match what gix expects.
    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=Test Author",
                "-c",
                "user.email=test@example.com",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .expect("git binary must exist on the dev machine");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// Fixture: 1 commit (`a.txt`), then `a.txt` modified, `b.txt` untracked.
    fn dirty_repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        git(root, &["init", "-q", "-b", "main"]);
        std::fs::write(root.join("a.txt"), b"one\n").expect("write a");
        git(root, &["add", "."]);
        git(root, &["commit", "-q", "-m", "first commit"]);
        std::fs::write(root.join("a.txt"), b"two\n").expect("modify a");
        std::fs::write(root.join("b.txt"), b"brand new\n").expect("write b");
        dir
    }

    #[test]
    fn status_detects_modified_and_untracked() {
        let dir = dirty_repo();
        let browser = RepoBrowser::open(dir.path()).expect("open");
        let files = browser.status().expect("status");
        let find = |p: &str| files.iter().find(|f| f.path == p).map(|f| f.state);
        assert_eq!(find("a.txt"), Some(FileState::Modified));
        assert_eq!(find("b.txt"), Some(FileState::Untracked));
        // Sorted by path.
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert!(
            paths.windows(2).all(|w| w[0] <= w[1]),
            "paths sorted: {paths:?}"
        );
    }

    #[test]
    fn status_detects_staged_addition() {
        let dir = dirty_repo();
        let root = dir.path();
        git(root, &["add", "b.txt"]);
        let browser = RepoBrowser::open(root).expect("open");
        let files = browser.status().expect("status");
        let b = files
            .iter()
            .find(|f| f.path == "b.txt")
            .expect("b.txt listed");
        // Staged new file, untouched on disk -> Added (absent from HEAD).
        assert_eq!(b.state, FileState::Added);
    }

    #[test]
    fn log_returns_commits_newest_first() {
        let dir = dirty_repo();
        let root = dir.path();
        git(root, &["add", "a.txt"]);
        git(root, &["commit", "-q", "-m", "second commit"]);
        git(
            root,
            &["commit", "-q", "--allow-empty", "-m", "third commit"],
        );
        let browser = RepoBrowser::open(root).expect("open");
        let commits = browser.log(10).expect("log");
        assert_eq!(commits.len(), 3);
        assert_eq!(commits[0].message, "third commit");
        assert_eq!(commits[1].message, "second commit");
        assert_eq!(commits[2].message, "first commit");
        assert_eq!(commits[0].sha.len(), 40);
        assert!(commits[0].unix_seconds >= commits[1].unix_seconds);
        assert_eq!(commits[2].author, "Test Author");
        // Limit is respected.
        assert_eq!(browser.log(2).expect("log2").len(), 2);
    }

    #[test]
    fn branches_lists_head_branch() {
        let dir = dirty_repo();
        let root = dir.path();
        git(root, &["branch", "feature/x"]);
        let browser = RepoBrowser::open(root).expect("open");
        let branches = browser.branches().expect("branches");
        let names: Vec<&str> = branches.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["feature/x", "main"]);
        let main = branches.iter().find(|b| b.name == "main").expect("main");
        assert!(main.is_head, "main must be the checked-out branch");
        assert!(
            !branches
                .iter()
                .find(|b| b.name == "feature/x")
                .unwrap()
                .is_head
        );
        assert_eq!(main.sha.len(), 40);
    }

    #[test]
    fn diff_worktree_covers_modified_and_new_files() {
        let dir = dirty_repo();
        let browser = RepoBrowser::open(dir.path()).expect("open");
        let all = browser.diff_worktree(None).expect("diff all");
        assert!(all.contains("diff --git a/a.txt b/a.txt"), "{all}");
        assert!(all.contains("-one"), "{all}");
        assert!(all.contains("+two"), "{all}");
        assert!(all.contains("diff --git a/b.txt b/b.txt"), "{all}");
        assert!(all.contains("+++ b/b.txt"), "untracked shown as creation");
        assert!(all.contains("+brand new"), "{all}");

        let single = browser.diff_worktree(Some("a.txt")).expect("diff one");
        assert!(single.contains("a/a.txt"));
        assert!(
            !single.contains("b.txt"),
            "single-file diff excludes others"
        );

        assert!(browser.diff_worktree(Some("../escape")).is_err());
        assert!(browser.diff_worktree(Some("/etc/passwd")).is_err());
    }

    #[test]
    fn diff_worktree_shows_deletions_against_head() {
        let dir = dirty_repo();
        let root = dir.path();
        std::fs::remove_file(root.join("a.txt")).expect("rm a.txt");
        let browser = RepoBrowser::open(root).expect("open");
        let all = browser.diff_worktree(None).expect("diff");
        assert!(all.contains("diff --git a/a.txt b/a.txt"));
        assert!(all.contains("-one"), "deleted content shown: {all}");
    }

    #[test]
    fn open_rejects_non_repository() {
        let dir = tempfile::tempdir().expect("tempdir");
        let err = RepoBrowser::open(dir.path()).expect_err("must fail");
        assert!(matches!(err, LocalError::Git(_)), "{err:?}");
    }
}
