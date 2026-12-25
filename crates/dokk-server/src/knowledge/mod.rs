#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]

pub mod access;
pub mod embedder;
#[cfg(test)]
mod flow_dirs_tests;
#[cfg(test)]
mod flow_files_tests;
#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod pg_chunks_tests;
#[cfg(test)]
mod pg_tests;
pub mod retrieval;
#[cfg(test)]
mod retrieval_tests;
pub mod routes;
pub mod routes_batch;
pub mod routes_dirs;
pub mod routes_files;
pub mod routes_search;
#[cfg(test)]
mod store_directory_tests;
#[cfg(test)]
mod store_tests;
pub mod stubs;
pub mod types;
