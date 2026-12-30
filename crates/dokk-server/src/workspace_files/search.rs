//! Bounded name/path search walk over the workspace roots.
#![allow(missing_docs)]

use std::path::{Path, PathBuf};

use super::confine::relative_path;
use super::types::WorkspaceFileSearchMatch;

pub(super) const SEARCH_MAX_DIRS: usize = 500;
pub(super) const SEARCH_MAX_FILES: usize = 5000;
pub(super) const SEARCH_MAX_MATCHES: usize = 200;

const IGNORED_DIR_NAMES: &[&str] = &[".git", "node_modules", "dist", "build", "target", ".next"];

/// The bounded-walk result: matches (sorted by path) plus a truncation flag.
pub(super) struct SearchResult {
    pub matches: Vec<WorkspaceFileSearchMatch>,
    pub truncated: bool,
}

pub(super) fn is_ignored_dir(name: &str) -> bool {
    IGNORED_DIR_NAMES.contains(&name)
}

pub(super) async fn search(
    roots: &[PathBuf],
    query: String,
    excluded: Vec<String>,
    include_hidden: bool,
) -> SearchResult {
    let mut walker = SearchWalker::new(query, excluded, include_hidden);
    for root in roots {
        walker.walk(root, root).await;
        if walker.truncated {
            break;
        }
    }
    walker
        .matches
        .sort_by(|left, right| left.path.cmp(&right.path));
    SearchResult {
        matches: walker.matches,
        truncated: walker.truncated,
    }
}

struct SearchWalker {
    query: String,
    excluded: Vec<String>,
    include_hidden: bool,
    dirs_visited: usize,
    files_visited: usize,
    matches: Vec<WorkspaceFileSearchMatch>,
    truncated: bool,
}

impl SearchWalker {
    fn new(query: String, excluded: Vec<String>, include_hidden: bool) -> Self {
        Self {
            query,
            excluded,
            include_hidden,
            dirs_visited: 0,
            files_visited: 0,
            matches: Vec::new(),
            truncated: false,
        }
    }

    async fn walk(&mut self, root: &Path, dir: &Path) {
        if self.dirs_visited >= SEARCH_MAX_DIRS {
            self.truncated = true;
            return;
        }
        self.dirs_visited += 1;
        let Ok(mut read) = tokio::fs::read_dir(dir).await else {
            return;
        };
        loop {
            if self.matches.len() >= SEARCH_MAX_MATCHES || self.files_visited >= SEARCH_MAX_FILES {
                self.truncated = true;
                return;
            }
            let Ok(Some(entry)) = read.next_entry().await else {
                break;
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_hidden = name.starts_with('.');
            if is_hidden && !self.include_hidden {
                continue;
            }
            let Ok(file_type) = entry.file_type().await else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            let relative = relative_path(&entry.path(), root);
            if self.is_excluded(&relative) {
                continue;
            }
            let is_dir = file_type.is_dir();
            if is_dir && is_ignored_dir(&name) {
                continue;
            }
            self.files_visited += 1;
            let kind = if is_dir { "directory" } else { "file" };
            let name_lower = name.to_lowercase();
            let relative_lower = relative.to_lowercase();
            if name_lower.contains(&self.query) || relative_lower.contains(&self.query) {
                if self.matches.len() >= SEARCH_MAX_MATCHES {
                    self.truncated = true;
                    return;
                }
                self.matches.push(WorkspaceFileSearchMatch {
                    path: relative,
                    name: name.clone(),
                    kind: kind.to_string(),
                });
            }
            if is_dir {
                Box::pin(self.walk(root, &entry.path())).await;
            }
        }
    }

    fn is_excluded(&self, relative: &str) -> bool {
        self.excluded.iter().any(|excluded| {
            let excluded = excluded.trim_end_matches('/');
            relative == excluded
                || relative
                    .strip_prefix(excluded)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
    }
}
