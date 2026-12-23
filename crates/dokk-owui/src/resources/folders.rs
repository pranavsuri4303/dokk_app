//! `folders` domain — wire types, resource client, and tests.

mod client;
mod types;

pub use client::FoldersResource;
#[allow(unused_imports)]
pub use types::*;

#[cfg(test)]
mod tests;
