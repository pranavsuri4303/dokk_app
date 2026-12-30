//! Stable `<code>: <message>` error constructors for the workspace-changes
//! surface. Every error maps onto an existing [`ServerError`] variant so the
//! global error envelope is unchanged.
#![allow(missing_docs)]

use crate::error::ServerError;

pub(super) fn outside_workspace(message: &str) -> ServerError {
    ServerError::Forbidden(format!("outside-workspace: {message}"))
}

pub(super) fn bad_request(message: &str) -> ServerError {
    ServerError::InvalidRequest(format!("bad-request: {message}"))
}

pub(super) fn not_a_git_repo() -> ServerError {
    ServerError::InvalidRequest("not-a-git-repo: workspace root is not a git repository".into())
}

pub(super) fn workspace_not_found() -> ServerError {
    ServerError::NotFound("not-found: workspace not found".into())
}

pub(super) fn git_timeout() -> ServerError {
    ServerError::Downstream("git command timed out".into())
}

pub(super) fn git_unavailable() -> ServerError {
    ServerError::Downstream("git is not available".into())
}
