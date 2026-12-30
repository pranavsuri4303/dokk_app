//! dokk-local — macOS-only local power tools (`#[cfg(target_os = "macos")]`).
//!
//! Owned by Dokk, never rebuilt server-side: fast local git repo
//! status/diff via `gix`, a native sandboxed PTY terminal via `portable-pty`,
//! and direct local Ollama (`http://localhost:11434`) offline fallback.
//! This crate is Mac-only by design: every module is gated behind
//! `cfg(target_os = "macos")`, so on other targets the crate compiles as an
//! empty shell exposing nothing (it must never be depended on by `dokk-client`
//! or `dokk-core` internals in a way that leaks macOS-only types across
//! `UniFFI`).
//!
//! Pinned API notes: `gix` 0.73, `portable-pty` 0.9, `reqwest` 0.13 (the
//! `rustls-tls` feature of 0.12 was renamed to `rustls` in 0.13). See the
//! individual module docs for version-specific workarounds.

#[cfg(target_os = "macos")]
pub mod error;
#[cfg(target_os = "macos")]
pub mod git;
#[cfg(target_os = "macos")]
pub mod ollama;
#[cfg(target_os = "macos")]
pub mod pty;

#[cfg(target_os = "macos")]
pub use error::LocalError;
#[cfg(target_os = "macos")]
pub use git::{BranchInfo, CommitInfo, FileState, FileStatus, RepoBrowser};
#[cfg(target_os = "macos")]
pub use ollama::{OllamaChatMessage, OllamaChunk, OllamaClient, OllamaModel};
#[cfg(target_os = "macos")]
pub use pty::PtySession;
