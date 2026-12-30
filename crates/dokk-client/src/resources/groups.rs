//! `groups` domain — wire types and resource client.

mod core;
mod types;

pub use core::GroupsResource;
#[allow(unused_imports)]
pub use types::*;

#[cfg(test)]
mod tests;
