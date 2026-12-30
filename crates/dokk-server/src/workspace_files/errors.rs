//! Stable `<code>: <message>` error constructors for the workspace-files surface.
//!
//! Every error maps onto an existing [`ServerError`] variant so the global error
//! envelope is unchanged; the leading code keeps the plan's error taxonomy
//! (`not-found`, `outside-workspace`, `too-large`, `not-text`,
//! `not-regular-file`, `not-directory`, `bad-request`) observable on the wire.
#![allow(missing_docs)]

use crate::error::ServerError;

pub(super) fn not_found(message: &str) -> ServerError {
    ServerError::NotFound(format!("not-found: {message}"))
}

pub(super) fn outside_workspace(message: &str) -> ServerError {
    ServerError::Forbidden(format!("outside-workspace: {message}"))
}

pub(super) fn bad_request(message: &str) -> ServerError {
    ServerError::InvalidRequest(format!("bad-request: {message}"))
}

pub(super) fn too_large() -> ServerError {
    ServerError::InvalidRequest("too-large: file exceeds the 32 MiB read limit".into())
}

pub(super) fn not_text() -> ServerError {
    ServerError::InvalidRequest("not-text: file is not valid UTF-8 text".into())
}

pub(super) fn not_regular_file() -> ServerError {
    ServerError::InvalidRequest("not-regular-file: path is not a regular file".into())
}

pub(super) fn not_directory() -> ServerError {
    ServerError::InvalidRequest("not-directory: path is not a directory".into())
}

pub(super) fn workspace_not_found() -> ServerError {
    ServerError::NotFound("not-found: workspace not found".into())
}
