//! Local git repo browser: read-only status, diff, log, and branch listing via `gix`.

mod browser;
mod internal;
pub mod types;

#[cfg(all(test, target_os = "macos"))]
mod tests;

pub use types::{BranchInfo, CommitInfo, FileState, FileStatus, RepoBrowser};
