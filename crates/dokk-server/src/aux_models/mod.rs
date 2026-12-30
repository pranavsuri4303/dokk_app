//! Per-task auxiliary model/effort routing (Wave 2).
#![allow(missing_docs)]

pub mod catalog;
pub mod resolve;
pub mod routes;
pub mod service;
pub mod types;

pub use resolve::ResolvedAuxModel;
pub use service::AuxModelService;

#[cfg(test)]
mod catalog_service_tests;
#[cfg(test)]
mod catalog_test_support;
#[cfg(test)]
mod catalog_tests;
#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod http_flow_tests;
