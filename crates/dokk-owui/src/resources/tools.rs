//! `tools` domain — wire types, resource client, and tests.

mod core;
mod types;

pub use core::ToolsResource;
#[allow(unused_imports)]
pub use types::*;

#[cfg(test)]
mod tests;
