//! Shared error type for all `dokk-local` subsystems.
//!
//! [`LocalError`] is the single fallible-return type across the git browser,
//! the PTY sandbox, and the Ollama fallback client so callers can match on one
//! enum at the FFI/CLI boundary.

use std::fmt;

/// Errors produced by any `dokk-local` subsystem.
#[derive(Debug, thiserror::Error)]
pub enum LocalError {
    /// A `gix` / repository-operation failure (already stringified so the
    /// concrete error type never leaks across module boundaries).
    #[error("git error: {0}")]
    Git(String),

    /// A `portable-pty` / process-spawn failure.
    #[error("pty error: {0}")]
    Pty(String),

    /// An Ollama protocol or availability failure.
    #[error("ollama error: {0}")]
    Ollama(String),

    /// An HTTP-level failure from the local Ollama endpoint.
    #[error("http error (status: {status:?}): {message}")]
    Http {
        /// HTTP status code, when the request completed and the server answered.
        status: Option<u16>,
        /// Human-readable description of the failure.
        message: String,
    },

    /// Underlying I/O failure (PTY pipes, file reads, sockets).
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

impl LocalError {
    /// Convenience constructor for [`LocalError::Git`] from any `Display`able.
    pub fn git<E: fmt::Display>(err: E) -> Self {
        Self::Git(err.to_string())
    }

    /// Convenience constructor for [`LocalError::Pty`] from any `Display`able.
    pub fn pty<E: fmt::Display>(err: E) -> Self {
        Self::Pty(err.to_string())
    }

    /// Convenience constructor for [`LocalError::Ollama`] from any
    /// `Display`able.
    pub fn ollama<E: fmt::Display>(err: E) -> Self {
        Self::Ollama(err.to_string())
    }

    /// Convenience constructor for [`LocalError::Http`] from a `reqwest`
    /// error, preserving the status code when the response was actually
    /// received.
    //
    // By-value on purpose: `LocalError::http` is designed to be passed
    // directly to `Result::map_err`, where the error arrives owned.
    #[allow(clippy::needless_pass_by_value)]
    pub fn http(err: reqwest::Error) -> Self {
        Self::Http {
            status: err.status().map(u16::from),
            message: err.to_string(),
        }
    }
}
