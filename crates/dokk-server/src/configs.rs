//! Configs domain: admin key-value config CRUD (`routers/configs.py`) and the
//! public `GET /api/config` app projection.
#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]

pub mod app_config;
#[cfg(test)]
mod app_config_tests;
#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod flow_more_tests;
#[cfg(test)]
mod flow_tests;
pub mod routes;
pub mod sections;
pub mod types;
