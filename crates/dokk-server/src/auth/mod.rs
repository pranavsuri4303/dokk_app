//! Auth application layer (P3): passwords, JWT, PKCE sessions, API keys,
//! account endpoints, and request authentication middleware.

#![allow(clippy::missing_errors_doc)]

pub mod account;
pub(crate) mod approval_page;
pub mod keys;
pub mod middleware;
pub mod passwords;
pub mod sessions;
pub mod sessions_types;
pub mod tokens;

#[cfg(test)]
pub(crate) mod flow_tests;
#[cfg(test)]
pub(crate) mod flow_tests_account;
#[cfg(test)]
pub(crate) mod flow_tests_approval;
