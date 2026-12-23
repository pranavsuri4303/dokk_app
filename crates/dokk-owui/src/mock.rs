//! An in-crate [`Transport`] double serving canned JSON and scripted byte
//! streams (audit A20).
//!
//! Public always (not feature-gated) so `dokk-cli` can be smoke-tested
//! offline and downstream tests never touch the network.
//!
//! A20 upgrades:
//! - records body **kind** and **content-type** per request (not just JSON),
//! - **query-aware routes** (path + query pairs match regardless of order),
//! - **auth-route guard**: an API key presented to a socket/session-only
//!   endpoint is a rule-2 violation and errors loudly,
//! - **scripted chunked streams** that can split UTF-8 multibyte characters
//!   and JSON tokens across chunks, with a poll counter so tests can prove
//!   a stream is never polled after `[DONE]`.

mod guard;
mod routing;
mod transport;

pub use guard::AuthKind;
pub use routing::CannedResponse;
pub use transport::{BodyKind, MockTransport, RecordedCall};

#[cfg(test)]
mod tests;
