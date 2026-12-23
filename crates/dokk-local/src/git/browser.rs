use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;

use gix::bstr::{BStr, ByteSlice};
use gix::objs::tree::EntryKind;
use gix::status::index_worktree::iter::Summary;
use similar::TextDiff;

use crate::error::LocalError;

use super::internal;
use super::types::{BranchInfo, CommitInfo, FileState, FileStatus, RepoBrowser};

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
                    worktree.insert(internal::path_to_string(entry.rela_path()), state);
                }
                gix::status::Item::TreeIndex(change) => {
                    let path = internal::path_to_string(change.location());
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
                internal::validate_rel_path(p)?;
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
                internal::read_optional(&work_path)?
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
