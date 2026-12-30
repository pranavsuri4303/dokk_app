//! Session search (Wave 2): lexical full-text over stored message content.
#![allow(missing_docs)]

pub mod routes;
pub mod service;
pub mod types;

#[cfg(test)]
mod flow_tests;
