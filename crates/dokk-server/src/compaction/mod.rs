//! Non-destructive history compaction (Wave 2).
#![allow(missing_docs)]

pub mod routes;
pub mod service;
pub mod types;

pub mod history;
pub mod meter;
pub mod summarizer;

#[cfg(test)]
mod flow_tests;
