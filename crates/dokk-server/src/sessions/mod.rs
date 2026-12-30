//! Read-only session event-log surface (owned server).
#![allow(missing_docs)]

pub mod routes;
pub mod service;
pub mod types;

#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod http_tests;
