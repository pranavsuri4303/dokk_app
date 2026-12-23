//! Platform-neutral transport layer.
//!
//! All `Open WebUI` REST traffic crosses this async trait so the core stays
//! WASM-ready: macOS/iOS ship [`HttpTransport`] (reqwest + rustls), tests ship
//! [`crate::mock::MockTransport`], and a WASM build can drop in a
//! `fetch`-based implementor without touching this crate's API surface.
//!
//! Contract note (rule 2 of CLAUDE.md): the transport carries an
//! [`crate::auth::AuthSource`] per request. `sk-...` API keys authenticate
//! REST **only**; they must never be presented to `/ws/socket.io`. The
//! realtime layer takes [`crate::auth::SessionTokens`] at the type level.
//!
//! Native clients must not look like browsers: `Open WebUI` rejects session
//! calls carrying `Origin`, `Referer`, `Sec-Fetch-*`, `X-WebUI-Client`, or
//! cookies. [`HttpTransport`] never sets any of those headers and uses a
//! cookie-free reqwest client.

#![allow(clippy::module_name_repetitions)] // `Transport*` names are the contract vocabulary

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

// Item needed by sibling test modules; encoding has no standalone public
// items (only inherent methods on types from other modules), so the glob
// is omitted here and multipart_boundary is re-exported explicitly.
#[allow(unused_imports)]
pub(crate) use encoding::multipart_boundary;

#[cfg(test)]
mod tests;
