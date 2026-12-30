//! Session search (Wave 2 + Wave A semantic): lexical full-text plus pgvector
//! semantic over stored message content.
#![allow(missing_docs)]

pub mod rank;
pub mod routes;
pub mod service;
pub mod types;

#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod semantic_tests;
#[cfg(test)]
mod workspace_scope_tests;
