//! Read-only git changes/diff browser over a workspace's main root (S14).
#![allow(missing_docs)]

mod confine;
mod errors;
mod git;
pub mod routes;
mod service;
mod types;

#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod http_tests;
#[cfg(test)]
mod test_support;
