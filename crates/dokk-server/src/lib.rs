//! dokk-server — owned Dokk server. axum HTTP, Postgres/pgvector
//! persistence, server-side agentic loop (rules 3/5).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// ACP (Agent Client Protocol) connector for external coding agents.
pub mod acp;
/// Server-side agentic loop and tool seam (rules 3/5, R8).
pub mod agent;
pub mod app;
mod app_routes;
pub mod approvals;
/// Auth application layer: passwords, JWT, PKCE sessions, API keys.
pub mod auth;
pub mod aux_models;
#[allow(missing_docs)]
pub mod chats;
pub mod compaction;
#[allow(missing_docs)]
pub mod completions;
pub mod config;
pub mod configs;
pub mod connections;
pub mod error;
pub mod files;
pub mod folders;
pub mod groups;
pub mod infra;
pub mod knowledge;
pub mod mcp;
#[allow(missing_docs)]
pub mod models;
pub mod pins;
pub mod prompts;
pub mod realtime;
pub mod search;
/// Read-only session event-log surface (owned server).
pub mod sessions;
pub mod store;
pub mod tools;
pub mod users;
/// Read-only git changes/diff browser over a workspace's main root.
pub mod workspace_changes;
/// Read-only filesystem browser over a workspace's ordered roots.
pub mod workspace_files;
pub mod workspaces;
