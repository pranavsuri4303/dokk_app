//! `files` domain — wire types and resource client.
//! Contract slice: `docs/api/domains/files.json`.
mod core;
mod types;

pub use core::FilesResource;
#[allow(unused_imports)]
pub use types::*;

#[cfg(test)]
mod tests;
