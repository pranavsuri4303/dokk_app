//! Path/ref confinement for the read-only git changes surface.
//!
//! A user-supplied `path` is validated before being appended after `--` in a
//! `git diff` invocation: NUL is bad input, an absolute path or any `..`
//! segment escapes the workspace, and a leading `-` could be parsed as a git
//! option. An optional `base` ref is validated to be a single non-flag token
//! (no NUL/whitespace/`..`, no leading `-`) before `rev-parse --verify`.
#![allow(missing_docs, clippy::module_name_repetitions)]

use crate::error::ServerError;

use super::errors::{bad_request, outside_workspace};

/// Validate a workspace-relative `path` destined for `git diff -- <path>`.
pub(super) fn confine_path(path: &str) -> Result<(), ServerError> {
    if path.is_empty() {
        return Err(bad_request("path is required"));
    }
    if path.contains('\0') {
        return Err(bad_request("path contains a NUL byte"));
    }
    if path.starts_with('-') {
        return Err(bad_request("path must not look like a git option"));
    }
    if path.starts_with('/') {
        return Err(outside_workspace("path is outside the workspace"));
    }
    for segment in path.split('/') {
        if segment == ".." {
            return Err(outside_workspace("path escapes the workspace"));
        }
    }
    Ok(())
}

/// Validate an optional `base` ref (no flag injection, no range/traversal).
pub(super) fn confine_base(base: &str) -> Result<(), ServerError> {
    if base.contains('\0')
        || base.chars().any(char::is_whitespace)
        || base.starts_with('-')
        || base.contains("..")
    {
        return Err(bad_request("base is not a valid ref"));
    }
    Ok(())
}
