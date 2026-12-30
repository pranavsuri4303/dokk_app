//! Workspace registry (Wave 2): project → environment → ordered dirs.
#![allow(missing_docs)]

pub mod routes;
pub mod service;
pub mod types;

#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod mock_store_tests;
#[cfg(test)]
mod session_flow_tests;
#[cfg(test)]
mod session_http_tests;
