use super::*;
use crate::auth::types::RawCredentials;
use crate::error::DokkClientError;

#[test]
fn approve_url_uses_plural_sessions_and_path_encoding() {
    let url = session_approve_url("https://srv.example/base/", "req id/1");
    assert_eq!(url, "https://srv.example/base/auth/sessions/req%20id%2F1");
    assert!(!url.contains('?'));
}

#[test]
fn auth_source_session_id_requires_pkce_session() {
    let session = AuthSource::Session(session_tokens());
    assert_eq!(session.session_id().unwrap(), SESSION_UUID);
    let err = AuthSource::ApiKey("sk-test".into())
        .session_id()
        .unwrap_err();
    assert!(
        matches!(err, DokkClientError::NotConfigured(ref m) if m.contains("PKCE session required — run dokk login"))
    );
}

#[test]
fn raw_credentials_and_pending_login_debug_redact_secrets() {
    let raw: RawCredentials = serde_json::from_value(json!({
        "session_id": SESSION_UUID,
        "token": "raw-access-secret",
        "token_type": "Bearer",
        "expires_at": 1_800_000_000_i64,
        "refresh_token": "raw-refresh-secret"
    }))
    .unwrap();
    let dbg = format!("{raw:?}");
    for secret in ["raw-access-secret", "raw-refresh-secret", SESSION_UUID] {
        assert!(!dbg.contains(secret), "leaked {secret} in {dbg}");
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let pending = PendingLogin {
            authorize_url: format!("https://srv.example/auth/sessions/{SESSION_UUID}"),
            tokens: session_tokens(),
        };
        let dbg = format!("{pending:?}");
        for secret in [SESSION_UUID, "secret-access-token", "secret-refresh-token"] {
            assert!(!dbg.contains(secret), "leaked {secret} in {dbg}");
        }
    }
}

#[test]
fn token_debug_never_leaks_material() {
    let dbg = format!("{:?}", session_tokens());
    assert!(!dbg.contains("secret-access-token"), "{dbg}");
    assert!(!dbg.contains("secret-refresh-token"), "{dbg}");
    assert!(!dbg.contains(SESSION_UUID), "{dbg}");
}

#[test]
fn request_target_and_query_parsing() {
    let head = "GET /callback?code=abc%20d&state=zz HTTP/1.1\r\nHost: x\r\n\r\n";
    let target = request_target(head).unwrap();
    let pairs = parse_query_pairs(target);
    assert_eq!(
        pairs,
        vec![
            ("code".to_string(), "abc d".to_string()),
            ("state".to_string(), "zz".to_string())
        ]
    );
    assert_eq!(parse_query_pairs("/callback"), Vec::new());
}
