use super::*;
use crate::error::DokkClientError;

#[tokio::test]
async fn create_session_request_sends_vendor_payload() {
    let mock = MockTransport::new();
    mock.canned(
        HttpMethod::Post,
        SESSION_REQUESTS_PATH,
        200,
        json!({ "session_id": SESSION_UUID }),
    );
    let state = valid_state();
    let challenge = s256_challenge(KAT_VERIFIER);
    let resp = create_session_request(
        &mock,
        SESSION_REQUEST_NAME,
        "http://127.0.0.1:9/callback",
        &state,
        &challenge,
    )
    .await
    .unwrap();
    assert_eq!(resp.session_id, SESSION_UUID);
    let (path, body) = mock.last_body().unwrap();
    assert_eq!(path, SESSION_REQUESTS_PATH);
    let body = body.expect("session request carries a body");
    assert_eq!(body["name"], SESSION_REQUEST_NAME);
    assert_eq!(body["redirect_uri"], "http://127.0.0.1:9/callback");
    assert_eq!(body["state"], state);
    assert_eq!(body["code_challenge"], challenge);
    // Vendor `extra=forbid`: no code_challenge_method or other fields.
    let obj = body.as_object().unwrap();
    assert_eq!(obj.len(), 4);
    assert!(obj.get("code_challenge_method").is_none());
}

#[tokio::test]
async fn create_session_request_rejects_invalid_fields_locally() {
    let mock = MockTransport::new();
    let challenge = s256_challenge(KAT_VERIFIER);
    let state = valid_state();
    let err = create_session_request(
        &mock,
        SESSION_REQUEST_NAME,
        "http://127.0.0.1:9/callback",
        "short",
        &challenge,
    )
    .await
    .unwrap_err();
    assert!(matches!(err, DokkClientError::InvalidInput(_)));
    let bad_challenge = "a".repeat(42);
    let err = create_session_request(
        &mock,
        SESSION_REQUEST_NAME,
        "http://127.0.0.1:9/callback",
        &state,
        &bad_challenge,
    )
    .await
    .unwrap_err();
    assert!(matches!(err, DokkClientError::InvalidInput(_)));
    let err = create_session_request(&mock, "", "http://127.0.0.1:9/callback", &state, &challenge)
        .await
        .unwrap_err();
    assert!(matches!(err, DokkClientError::InvalidInput(_)));
    assert_eq!(mock.call_count(), 0);
}

#[tokio::test]
async fn create_session_request_validates_loopback_redirect_uri() {
    let mock = MockTransport::new();
    let challenge = s256_challenge(KAT_VERIFIER);
    let state = valid_state();
    for bad in [
        "https://127.0.0.1:9/callback",     // not http
        "http://localhost:9/callback",      // not 127.0.0.1
        "http://127.0.0.1/callback",        // no explicit port
        "http://127.0.0.1:0/callback",      // port 0
        "http://user@127.0.0.1:9/callback", // userinfo
        "http://127.0.0.1:9/callback?x=1",  // query
        "http://127.0.0.1:9/callback#frag", // fragment
    ] {
        let err = create_session_request(&mock, SESSION_REQUEST_NAME, bad, &state, &challenge)
            .await
            .unwrap_err();
        assert!(
            matches!(err, DokkClientError::InvalidInput(_)),
            "{bad}: {err:?}"
        );
    }
    assert_eq!(mock.call_count(), 0);
    mock.canned(
        HttpMethod::Post,
        SESSION_REQUESTS_PATH,
        200,
        json!({ "session_id": SESSION_UUID }),
    );
    create_session_request(
        &mock,
        SESSION_REQUEST_NAME,
        "http://127.0.0.1:43210/callback",
        &state,
        &challenge,
    )
    .await
    .unwrap_or_else(|e| panic!("valid loopback rejected: {e:?}"));
}

#[tokio::test]
async fn exchange_validates_code_verifier_length_and_charset() {
    let mock = MockTransport::new();
    for bad in [
        "short",
        &"a".repeat(42),
        &"a".repeat(129),
        &("a".repeat(43) + "!"),
    ] {
        let err = exchange_session_code(
            &mock,
            SESSION_UUID,
            "code",
            bad,
            "http://127.0.0.1:9/callback",
        )
        .await
        .unwrap_err();
        assert!(
            matches!(err, DokkClientError::InvalidInput(_)),
            "{bad}: {err:?}"
        );
    }
    assert_eq!(mock.call_count(), 0);
}

#[tokio::test]
async fn exchange_sends_vendor_payload_and_parses_credentials() {
    let mock = MockTransport::new();
    mock.canned(
        HttpMethod::Post,
        SESSION_EXCHANGE_PATH,
        200,
        json!({
            "session_id": SESSION_UUID,
            "token": "access-jwt",
            "token_type": "Bearer",
            "expires_at": 1_800_000_000_i64,
            "refresh_token": "refresh-jwt",
            "refresh_expires_at": 1_900_000_000_i64
        }),
    );
    let verifier = generate_code_verifier();
    let tokens = exchange_session_code(
        &mock,
        SESSION_UUID,
        "code-123",
        &verifier,
        "http://127.0.0.1:9/callback",
    )
    .await
    .unwrap();
    assert_eq!(tokens.session_id, SESSION_UUID);
    assert_eq!(tokens.access_token, "access-jwt");
    assert_eq!(tokens.refresh_token.as_deref(), Some("refresh-jwt"));
    assert_eq!(tokens.expires_at_unix_ms, 1_800_000_000_000);
    assert_eq!(tokens.refresh_expires_at_unix_ms, 1_900_000_000_000);
    let (path, body) = mock.last_body().unwrap();
    assert_eq!(path, SESSION_EXCHANGE_PATH);
    let body = body.unwrap();
    assert_eq!(body["session_id"], SESSION_UUID);
    assert_eq!(body["code"], "code-123");
    assert_eq!(body["code_verifier"], verifier);
    assert_eq!(body["redirect_uri"], "http://127.0.0.1:9/callback");
    assert_eq!(body.as_object().unwrap().len(), 4);
}

#[tokio::test]
async fn signin_sends_credentials_and_parses_tokens_and_profile() {
    let mock = MockTransport::new();
    mock.canned(
        HttpMethod::Post,
        SIGNIN_PATH,
        200,
        json!({
            "token": "access-jwt",
            "token_type": "Bearer",
            "refresh_token": "refresh-jwt",
            "expires_at": 1_800_000_000_i64,
            "refresh_expires_at": 1_900_000_000_i64,
            "id": "user-1",
            "email": "a@b.c",
            "name": "Alice",
            "role": "admin",
            "profile_image_url": "https://example.invalid/a.png"
        }),
    );
    let outcome = signin(&mock, "a@b.c", "hunter2").await.unwrap();
    assert_eq!(outcome.tokens.access_token, "access-jwt");
    assert_eq!(outcome.tokens.refresh_token.as_deref(), Some("refresh-jwt"));
    assert_eq!(outcome.tokens.expires_at_unix_ms, 1_800_000_000_000);
    assert_eq!(outcome.tokens.refresh_expires_at_unix_ms, 1_900_000_000_000);
    assert!(
        outcome.tokens.session_id.is_empty(),
        "signin has no PKCE session id"
    );
    assert_eq!(outcome.profile.id, "user-1");
    assert_eq!(outcome.profile.email, "a@b.c");
    assert_eq!(outcome.profile.name, "Alice");
    assert_eq!(outcome.profile.role, "admin");
    assert_eq!(
        outcome.profile.profile_image_url.as_deref(),
        Some("https://example.invalid/a.png")
    );

    let (path, body) = mock.last_body().unwrap();
    assert_eq!(path, SIGNIN_PATH);
    let body = body.expect("signin carries a body");
    assert_eq!(body["email"], "a@b.c");
    assert_eq!(body["password"], "hunter2");
    assert_eq!(body.as_object().unwrap().len(), 2);
}

#[tokio::test]
async fn signin_without_refresh_expiry_defaults_to_zero() {
    let mock = MockTransport::new();
    mock.canned(
        HttpMethod::Post,
        SIGNIN_PATH,
        200,
        json!({
            "token": "access-jwt",
            "token_type": "Bearer",
            "expires_at": 1_800_000_000_i64,
            "id": "user-1",
            "email": "a@b.c",
            "name": "Alice",
            "role": "user",
            "profile_image_url": null
        }),
    );
    let outcome = signin(&mock, "a@b.c", "hunter2").await.unwrap();
    assert_eq!(outcome.tokens.refresh_token, None);
    assert_eq!(outcome.tokens.refresh_expires_at_unix_ms, 0);
    assert_eq!(outcome.profile.profile_image_url, None);
}

#[tokio::test]
async fn signin_maps_401_and_400_to_http_errors() {
    let mock = MockTransport::new();
    mock.canned(
        HttpMethod::Post,
        SIGNIN_PATH,
        401,
        json!({ "detail": "Invalid email or password." }),
    );
    let err = signin(&mock, "a@b.c", "wrong").await.unwrap_err();
    assert!(matches!(err, DokkClientError::Http { status: 401, .. }));

    let mock = MockTransport::new();
    mock.canned(
        HttpMethod::Post,
        SIGNIN_PATH,
        400,
        json!({ "detail": "bad input" }),
    );
    let err = signin(&mock, "a@b.c", "wrong").await.unwrap_err();
    assert!(matches!(err, DokkClientError::Http { status: 400, .. }));
}
