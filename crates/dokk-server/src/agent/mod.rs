//! Server-side agentic loop (rules 3/5, R8).

pub mod backend;
#[cfg(test)]
mod backend_tests;
pub mod capability;
pub mod r#loop;
pub mod rag;
pub mod tool;
