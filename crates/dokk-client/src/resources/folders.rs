//! `folders` domain — wire types, resource client, and tests.

mod core;
mod extra;
mod types;

pub use core::FoldersResource;
#[allow(unused_imports)]
pub use types::*;

#[cfg(test)]
mod tests;
