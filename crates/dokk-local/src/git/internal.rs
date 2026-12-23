use std::path::{Component, Path};

use gix::bstr::{BStr, ByteSlice};

use crate::error::LocalError;

/// Lossy-UTF-8 rendering of a repository-relative path.
pub(in crate::git) fn path_to_string(path: &BStr) -> String {
    path.to_str_lossy().into_owned()
}

/// Reject absolute paths and any `..`/root component so callers cannot make
/// the browser read outside the worktree.
pub(in crate::git) fn validate_rel_path(path: &str) -> Result<(), LocalError> {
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
pub(in crate::git) fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, LocalError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err.into()),
    }
}
