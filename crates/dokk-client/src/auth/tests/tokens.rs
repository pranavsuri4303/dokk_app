use super::*;
use crate::auth::types::RawCredentials;

#[test]
fn refresh_due_uses_configured_lead_window() {
    let mut tokens = session_tokens();
    tokens.expires_at_unix_ms = 1_000_000_000_000;
    // Two minutes before expiry → still fresh.
    assert!(!tokens.refresh_due(tokens.expires_at_unix_ms - (REFRESH_LEAD_MS + 60_000)));
    // Thirty seconds before expiry → due.
    assert!(tokens.refresh_due(tokens.expires_at_unix_ms - 30_000));
    // Expired → due.
    assert!(tokens.refresh_due(tokens.expires_at_unix_ms + 1));
}

#[test]
fn credentials_convert_vendor_seconds_explicitly() {
    let raw: RawCredentials = serde_json::from_value(json!({
        "session_id": SESSION_UUID,
        "token": "at",
        "token_type": "Bearer",
        "expires_at": 1_800_000_000_i64,
        "refresh_token": "rt",
        "refresh_expires_at": 1_900_000_000_i64
    }))
    .unwrap();
    let t = raw.into_tokens(None, None);
    assert_eq!(t.session_id, SESSION_UUID);
    assert_eq!(t.access_token, "at");
    assert_eq!(t.expires_at_unix_ms, 1_800_000_000_000);
    assert_eq!(t.refresh_expires_at_unix_ms, 1_900_000_000_000);
    assert_eq!(t.refresh_token.as_deref(), Some("rt"));
}

#[test]
fn expiry_conversion_is_not_a_magnitude_heuristic() {
    // A seconds value is always multiplied once; a millisecond-looking
    // number is not passed through as-is.
    assert_eq!(unix_seconds_to_ms(10), 10_000);
    assert_eq!(
        unix_seconds_to_ms(20_000_000_000_000_i64),
        20_000_000_000_000_000
    );
    assert_eq!(unix_seconds_to_ms(20_000_000_000_000_000_i64), i64::MAX);
}

#[test]
fn refresh_response_omitting_refresh_token_preserves_prior() {
    let prior = session_tokens();
    let raw: RawCredentials = serde_json::from_value(json!({
        "token": "new-at",
        "expires_at": 1_800_000_000_i64
    }))
    .unwrap();
    let t = raw.into_tokens(Some(&prior), None);
    assert_eq!(t.access_token, "new-at");
    assert_eq!(t.refresh_token.as_deref(), Some("secret-refresh-token"));
    // session_id and refresh_expires_at also fall back to the prior tokens
    assert_eq!(t.session_id, SESSION_UUID);
    assert_eq!(t.refresh_expires_at_unix_ms, 2_000_000_000_000);
}
