//! dokk-server — owned Dokk server. axum HTTP, Postgres/pgvector
//! persistence, server-side agentic loop (rules 3/5).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// Server-side agentic loop and tool seam (rules 3/5, R8).
pub mod agent;
pub mod app;
mod app_routes;
pub mod approvals;
/// Auth application layer: passwords, JWT, PKCE sessions, API keys.
pub mod auth;
#[allow(missing_docs)]
pub mod chats;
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
#[allow(missing_docs)]
pub mod models;
pub mod pins;
pub mod prompts;
pub mod realtime;
pub mod store;
pub mod tools;
pub mod users;
