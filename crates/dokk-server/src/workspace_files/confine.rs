//! Path confinement for the read-only workspace filesystem browser.
//!
//! Every requested path is normalized lexically (NUL rejected as bad input,
//! `..` segments rejected as an escape), resolved against the workspace's
//! ordered roots (relative paths against the main root), and re-checked after
//! symlink resolution so a directory symlink is followed only when its resolved
//! target stays inside a root. A final symlink on a file/stat read is rejected
//! even when it points inside; no content is ever followed for entries.
#![allow(missing_docs, clippy::module_name_repetitions)]

use std::path::{Path, PathBuf};

use crate::error::ServerError;

use super::errors::{bad_request, not_found, outside_workspace};

/// A lexically normalized absolute candidate inside some root (before symlink
/// resolution).
pub(super) struct Candidate {
    pub absolute: PathBuf,
}

/// A directory resolved to its canonical physical path, inside a root.
pub(super) struct ResolvedDir {
    pub canonical: PathBuf,
    pub relative: String,
}

/// A file/entry resolved to its physical path (parent canonicalized, final
/// component never a symlink), inside a root.
pub(super) struct ResolvedFile {
    pub absolute: PathBuf,
    pub relative: String,
    pub metadata: std::fs::Metadata,
}

/// Split a query path into segments, rejecting NUL and `..`.
fn segments(path: &str) -> Result<Vec<String>, ServerError> {
    if path.contains('\0') {
        return Err(bad_request("path contains a NUL byte"));
    }
    let mut out = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => return Err(outside_workspace("path escapes the workspace")),
            other => out.push(other.to_string()),
        }
    }
    Ok(out)
}

/// Lexically resolve a query path into an absolute candidate inside a root.
pub(super) fn resolve(
    roots: &[PathBuf],
    main: &Path,
    raw: Option<&str>,
) -> Result<Candidate, ServerError> {
    let raw = raw.unwrap_or("");
    let parts = segments(raw)?;
    let absolute = if raw.starts_with('/') {
        let mut path = PathBuf::from("/");
        for part in &parts {
            path.push(part);
        }
        path
    } else {
        let mut path = main.to_path_buf();
        for part in &parts {
            path.push(part);
        }
        path
    };
    containing_root(roots, &absolute)?;
    Ok(Candidate { absolute })
}

/// Resolve a directory for listing: follow directory symlinks, stay inside a root.
pub(super) async fn resolve_dir(
    roots: &[PathBuf],
    main: &Path,
    raw: Option<&str>,
) -> Result<ResolvedDir, ServerError> {
    let candidate = resolve(roots, main, raw)?;
    let canonical = tokio::fs::canonicalize(&candidate.absolute)
        .await
        .map_err(|_| not_found("path not found"))?;
    let root = containing_root(roots, &canonical)?;
    let metadata = tokio::fs::metadata(&canonical)
        .await
        .map_err(|_| not_found("path not found"))?;
    if !metadata.is_dir() {
        return Err(super::errors::not_directory());
    }
    let relative = relative_path(&canonical, &root);
    Ok(ResolvedDir {
        canonical,
        relative,
    })
}

/// Resolve a file for read/stat: reject a final symlink, stay inside a root.
pub(super) async fn resolve_file(
    roots: &[PathBuf],
    main: &Path,
    raw: Option<&str>,
) -> Result<ResolvedFile, ServerError> {
    let candidate = resolve(roots, main, raw)?;
    let parent = candidate
        .absolute
        .parent()
        .map_or_else(|| PathBuf::from("/"), Path::to_path_buf);
    let name = candidate
        .absolute
        .file_name()
        .ok_or_else(|| not_found("path not found"))?;
    let canonical_parent = tokio::fs::canonicalize(&parent)
        .await
        .map_err(|_| not_found("path not found"))?;
    let root = containing_root(roots, &canonical_parent)?;
    let absolute = canonical_parent.join(name);
    let metadata = tokio::fs::symlink_metadata(&absolute)
        .await
        .map_err(|_| not_found("path not found"))?;
    if metadata.file_type().is_symlink() {
        return Err(outside_workspace(
            "symlinks are not followed for file reads",
        ));
    }
    let relative = relative_path(&absolute, &root);
    Ok(ResolvedFile {
        absolute,
        relative,
        metadata,
    })
}

/// The root that contains `path` (longest match), else an escape error.
pub(super) fn containing_root(roots: &[PathBuf], path: &Path) -> Result<PathBuf, ServerError> {
    roots
        .iter()
        .filter(|root| path.starts_with(root))
        .max_by_key(|root| root.as_os_str().len())
        .cloned()
        .ok_or_else(|| outside_workspace("path is outside the workspace"))
}

/// `path` relative to `root`, POSIX separators, root itself as the empty string.
pub(super) fn relative_path(path: &Path, root: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(Path::new(""));
    relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}
