//! Test helpers and module declarations for auth tests.
//!
//! Shared test fixtures re-export everything from the parent `auth` module so
//! child test modules can reach both production types and shared fixtures via
//! a single `use super::*;`.

pub use super::*;
use crate::mock::MockTransport;
use crate::transport::HttpMethod;
use serde_json::json;

pub(crate) const KAT_VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
pub(crate) const KAT_CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
pub(crate) const SESSION_UUID: &str = "11111111-2222-4333-8444-555555555555";

pub(crate) fn valid_state() -> String {
    random_state(32)
}

pub(crate) fn session_tokens() -> SessionTokens {
    SessionTokens {
        session_id: SESSION_UUID.into(),
        access_token: "secret-access-token".into(),
        refresh_token: Some("secret-refresh-token".into()),
        expires_at_unix_ms: 1_000_000_000_000,
        refresh_expires_at_unix_ms: 2_000_000_000_000,
    }
}

mod endpoints;
#[cfg(not(target_arch = "wasm32"))]
mod loopback;
mod misc;
mod pkce;
mod refresh;
mod tokens;
mod wire_coverage_anchor;
