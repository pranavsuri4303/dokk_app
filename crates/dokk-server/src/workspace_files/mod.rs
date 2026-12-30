//! Read-only filesystem browser over a workspace's ordered roots (S13).
#![allow(missing_docs)]

mod confine;
mod errors;
pub mod routes;
mod search;
mod service;
mod types;

#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod http_tests;
#[cfg(test)]
mod search_tests;
#[cfg(test)]
mod test_support;
