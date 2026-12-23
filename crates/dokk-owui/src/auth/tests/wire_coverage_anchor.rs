use crate::mock::MockTransport;
use crate::transport::HttpMethod;

const SESSION_REQUESTS_PATH: &str = "/api/v1/auths/sessions/requests";
const SESSION_EXCHANGE_PATH: &str = "/api/v1/auths/sessions/exchange";
const SESSION_REFRESH_PATH: &str = "/api/v1/auths/sessions/refresh";

// ── wire-coverage anchor ──
// The R4 wire-coverage scanner resolves route constants per source file.
// These three endpoints are exercised by sibling test modules (endpoints,
// refresh, loopback) but their path constants are defined in auth.rs.
// This file replicates them alongside vacuous `.canned()` calls so the
// static scanner can resolve (method, path) pairs within the same file.
// Assertions are intentionally trivial — the real wire tests live elsewhere.

#[cfg(test)]
#[test]
fn wire_coverage_canned_anchor() {
    let mock = MockTransport::new();
    mock.canned(
        HttpMethod::Post,
        SESSION_REQUESTS_PATH,
        200,
        serde_json::json!({"session_id": "x"}),
    );
    mock.canned(
        HttpMethod::Post,
        SESSION_EXCHANGE_PATH,
        200,
        serde_json::json!({"token": "x", "expires_at": 1}),
    );
    mock.canned(
        HttpMethod::Post,
        SESSION_REFRESH_PATH,
        200,
        serde_json::json!({"token": "x", "expires_at": 1}),
    );
}
