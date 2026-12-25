//! CONNECT / `user-join` credential verification tests (rule 2, contract `realtime.json`).

use chrono::{Duration as ChronoDuration, Utc};
use serde_json::json;
use uuid::Uuid;

use super::auth::{
    parse_connect_token, parse_rotation_token, verify_socket_token, SocketAuthRejection,
    SocketIdentity,
};
use super::test_support::{TestRealtime, TEST_SECRET};
use crate::auth::sessions_types::sha256_hex;
use crate::auth::tokens;
use crate::store::{CredentialRecord, SessionRecord};

#[test]
fn parse_connect_token_shapes() {
    assert_eq!(
        parse_connect_token(Some(&json!({"token": "abc"}))),
        Some("abc")
    );
    assert_eq!(parse_connect_token(Some(&json!({}))), None);
    assert_eq!(parse_connect_token(Some(&json!({"token": 5}))), None);
    assert_eq!(parse_connect_token(Some(&json!({"token": null}))), None);
    assert_eq!(parse_connect_token(None), None);
}

#[test]
fn parse_rotation_token_shapes() {
    assert_eq!(
        parse_rotation_token(&json!({"auth": {"token": "xyz"}})),
        Some("xyz")
    );
    assert_eq!(parse_rotation_token(&json!({"auth": {}})), None);
    assert_eq!(parse_rotation_token(&json!({"token": "xyz"})), None);
    assert_eq!(parse_rotation_token(&json!({})), None);
}

#[test]
fn parse_token_of_empty_string_is_some_then_rejected() {
    assert_eq!(parse_connect_token(Some(&json!({"token": ""}))), Some(""));
}

#[tokio::test]
async fn valid_session_token_resolves_identity() {
    let rt = TestRealtime::new();
    let (user_id, _, token) = rt.add_session("Ada").await;
    let identity = verify_socket_token(&rt.ctx, &token).await.unwrap();
    assert_eq!(
        identity,
        SocketIdentity {
            user_id,
            name: "Ada".into()
        }
    );
}

#[tokio::test]
async fn identity_ack_is_id_and_name_only() {
    let id = Uuid::now_v7();
    let ack = SocketIdentity {
        user_id: id,
        name: "Ada".into(),
    }
    .ack();
    assert_eq!(ack, json!({"id": id.to_string(), "name": "Ada"}));
}

#[tokio::test]
async fn api_key_is_rejected_on_socket() {
    let rt = TestRealtime::new();
    let err = verify_socket_token(&rt.ctx, "sk-1234567890abcdef")
        .await
        .unwrap_err();
    assert_eq!(err, SocketAuthRejection::ApiKeyRejected);
}

#[tokio::test]
async fn empty_and_garbage_tokens_are_rejected() {
    let rt = TestRealtime::new();
    assert_eq!(
        verify_socket_token(&rt.ctx, "").await.unwrap_err(),
        SocketAuthRejection::MissingToken
    );
    assert_eq!(
        verify_socket_token(&rt.ctx, "not-a-jwt").await.unwrap_err(),
        SocketAuthRejection::InvalidToken
    );
}

#[tokio::test]
async fn refresh_token_is_rejected() {
    let rt = TestRealtime::new();
    let (_, session_id, _) = rt.add_session("Ada").await;
    let refresh = tokens::create_refresh_token(session_id, TEST_SECRET).unwrap();
    assert_eq!(
        verify_socket_token(&rt.ctx, &refresh).await.unwrap_err(),
        SocketAuthRejection::InvalidToken
    );
}

#[tokio::test]
async fn unknown_session_is_rejected() {
    let rt = TestRealtime::new();
    let token = tokens::create_access_token(Uuid::now_v7(), TEST_SECRET).unwrap();
    assert_eq!(
        verify_socket_token(&rt.ctx, &token).await.unwrap_err(),
        SocketAuthRejection::InvalidToken
    );
}

#[tokio::test]
async fn wrong_secret_is_rejected() {
    let rt = TestRealtime::new();
    let (_, _, token) = rt.add_session("Ada").await;
    let other = super::context::RealtimeContext {
        jwt_secret: "different-secret-key-material-for-hs256-at-least-32b".into(),
        ..rt.ctx.clone()
    };
    assert_eq!(
        verify_socket_token(&other, &token).await.unwrap_err(),
        SocketAuthRejection::InvalidToken
    );
}

#[tokio::test]
async fn expired_session_is_rejected() {
    let rt = TestRealtime::new();
    let (user_id, session_id, _) = rt.add_session("Ada").await;
    let token = tokens::create_access_token(session_id, TEST_SECRET).unwrap();
    let now = Utc::now();
    rt.sessions
        .insert(SessionRecord {
            id: session_id,
            user_id: Some(user_id),
            token_hash: Some(sha256_hex(&token)),
            refresh_token_hash: None,
            data: json!({ "credential_version": 0 }),
            expires_at: now - ChronoDuration::seconds(1),
            idle_timeout_sec: None,
            created_at: now - ChronoDuration::hours(2),
        })
        .await;
    assert_eq!(
        verify_socket_token(&rt.ctx, &token).await.unwrap_err(),
        SocketAuthRejection::InvalidToken
    );
}

#[tokio::test]
async fn credential_version_mismatch_is_rejected() {
    let rt = TestRealtime::new();
    let (user_id, _, token) = rt.add_session("Ada").await;
    rt.credentials
        .insert(CredentialRecord {
            user_id,
            password_hash: "argon2-hash".into(),
            version: 1,
        })
        .await;
    assert_eq!(
        verify_socket_token(&rt.ctx, &token).await.unwrap_err(),
        SocketAuthRejection::InvalidToken
    );
}

#[tokio::test]
async fn missing_user_row_is_rejected() {
    let rt = TestRealtime::new();
    let user_id = Uuid::now_v7();
    let session_id = Uuid::now_v7();
    let token = tokens::create_access_token(session_id, TEST_SECRET).unwrap();
    let now = Utc::now();
    rt.sessions
        .insert(SessionRecord {
            id: session_id,
            user_id: Some(user_id),
            token_hash: Some(sha256_hex(&token)),
            refresh_token_hash: None,
            data: json!({ "credential_version": 0 }),
            expires_at: now + ChronoDuration::hours(1),
            idle_timeout_sec: None,
            created_at: now,
        })
        .await;
    assert_eq!(
        verify_socket_token(&rt.ctx, &token).await.unwrap_err(),
        SocketAuthRejection::InvalidToken
    );
}

#[test]
fn rejection_messages_are_generic_and_never_echo_tokens() {
    for rejection in [
        SocketAuthRejection::MissingToken,
        SocketAuthRejection::ApiKeyRejected,
        SocketAuthRejection::InvalidToken,
        SocketAuthRejection::LookupFailed,
    ] {
        let msg = rejection.to_string();
        assert!(!msg.contains("sk-"), "{msg}");
        assert!(!msg.contains("eyJ"), "{msg}");
    }
}
