//! Auth: `sk-...` API keys for REST, PKCE sessions for REST + realtime.
//!
//! Contract rule 2: the type-level split prevents feeding an API key to
//! [`crate::realtime::RealtimeTransport::connect`] — only [`SessionTokens`] works.

mod endpoints;
#[cfg(not(target_arch = "wasm32"))]
mod loopback;
mod pkce;
#[cfg(not(target_arch = "wasm32"))]
mod refresh;
mod types;

pub use endpoints::{
    create_session_request, exchange_session_code, signin, SESSION_EXCHANGE_PATH,
    SESSION_REFRESH_PATH, SESSION_REQUESTS_PATH, SIGNIN_PATH,
};
#[cfg(not(target_arch = "wasm32"))]
pub use endpoints::{refresh_session, refresh_session_with};
#[cfg(not(target_arch = "wasm32"))]
pub use loopback::{PendingLogin, PkceFlow};
pub use pkce::{
    form_urlencoded_escape, is_valid_code_verifier, parse_query_pairs, request_target,
    s256_challenge, session_approve_url, VERIFIER_MAX_LEN, VERIFIER_MIN_LEN,
};
#[cfg(not(target_arch = "wasm32"))]
pub use pkce::{generate_code_verifier, generate_code_verifier_of, random_state, random_uuid_v4};
#[cfg(not(target_arch = "wasm32"))]
pub use refresh::{ensure_fresh_session, SessionRefresher};
pub use types::{
    now_unix_ms, unix_seconds_to_ms, AuthSource, SessionRequestPayload, SessionRequestResponse,
    SessionTokens, SignInOutcome, SignInProfile, CODE_CHALLENGE_LEN, DEFAULT_SESSION_LIFETIME_MS,
    REFRESH_LEAD_MS, SESSION_REQUEST_NAME, STATE_MAX_LEN, STATE_MIN_LEN,
};

#[cfg(test)]
mod tests;
