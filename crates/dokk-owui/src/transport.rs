//! Platform-neutral transport layer — trait, types, HTTP, encoding.

#![allow(clippy::module_name_repetitions)]

mod trait_mod;

mod encoding;
mod path;
mod types;

#[cfg(not(target_arch = "wasm32"))]
mod http;

pub use path::*;
pub use trait_mod::*;
pub use types::*;

#[cfg(not(target_arch = "wasm32"))]
pub use http::*;

#[allow(unused_imports)]
pub(crate) use encoding::multipart_boundary;

#[cfg(test)]
mod tests;
