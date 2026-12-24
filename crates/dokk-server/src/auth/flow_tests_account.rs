//! End-to-end HTTP flow tests for account + API-key surfaces: bootstrap,
//! ownership, key lifecycle, password change, and signin negatives.

use axum::http::StatusCode;
use chrono::{Duration, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::auth::flow_tests::{bearer_req, body_json, harness, json_req, send, signin, signup};
use crate::auth::passwords;
use crate::auth::sessions_types::sha256_hex;
use crate::store::{ApiKeyRecord, CredentialStore, UserRecord};

// ── Test 3: API-key lifecycle ────────────────────────────────────────────

#[tokio::test]
async fn api_key_create_use_revoke() {
    let h = harness();
    signup(&h.app, "a@test.local").await;
    let (_, signin_body, _) = signin(&h.app, "a@test.local", "testpass123").await;
    let token = signin_body["token"].as_str().unwrap().to_string();

    // Create a key; raw sk- value returned once.
    let req = bearer_req(
        "POST",
        "/api/v1/auths/api_keys",
        &token,
        Some(json!({"name": "cli"})),
    );
    let resp = send(&h.app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let created = body_json(resp).await;
    let raw_key = created["key"].as_str().unwrap().to_string();
    assert!(raw_key.starts_with("sk-"));
    let key_id = created["id"].as_str().unwrap().to_string();

    // The raw key authenticates /me.
    let req = bearer_req("GET", "/api/v1/auths/me", &raw_key, None);
    let resp = send(&h.app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["email"], "a@test.local");

    // Revoke it.
    let req = bearer_req(
        "DELETE",
        &format!("/api/v1/auths/api_keys/{key_id}"),
        &token,
        None,
    );
    let resp = send(&h.app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["status"], "revoked");

    // The revoked key no longer authenticates.
    let req = bearer_req("GET", "/api/v1/auths/me", &raw_key, None);
    let resp = send(&h.app, req).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn api_key_list_excludes_raw_values() {
    let h = harness();
    signup(&h.app, "a@test.local").await;
    let (_, sb, _) = signin(&h.app, "a@test.local", "testpass123").await;
    let token = sb["token"].as_str().unwrap();
    let req = bearer_req(
        "POST",
        "/api/v1/auths/api_keys",
        token,
        Some(json!({"name": "k1"})),
    );
    send(&h.app, req).await;

    let req = bearer_req("GET", "/api/v1/auths/api_keys", token, None);
    let resp = send(&h.app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let list = body_json(resp).await;
    let keys = list["keys"].as_array().unwrap();
    assert_eq!(keys.len(), 1);
    assert!(keys[0].get("key").is_none(), "raw key must never be listed");
    assert_eq!(keys[0]["name"], "k1");
}

// ── Test 4: first-admin bootstrap ────────────────────────────────────────

#[tokio::test]
async fn first_user_admin_then_signup_disabled() {
    let h = harness();
    let (st, body, _) = signup(&h.app, "first@test.local").await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(body["role"], "admin");

    let (st, body, _) = signup(&h.app, "second@test.local").await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    assert_eq!(body["error"], "Signup is disabled.");
}

#[tokio::test]
async fn signup_duplicate_email_conflict() {
    let h = harness();
    // Insert a second user directly so signup stays enabled for the dup check.
    let (st, _, _) = signup(&h.app, "first@test.local").await;
    assert_eq!(st, StatusCode::OK);
    // first signup disabled signup; re-enable to exercise the duplicate path.
    h.signup_enabled
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let (st, body, _) = signup(&h.app, "first@test.local").await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(body["error"], "Email already registered.");
}

// ── Test 5: key ownership ────────────────────────────────────────────────

#[tokio::test]
async fn user_cannot_revoke_anothers_key() {
    let h = harness();
    signup(&h.app, "a@test.local").await;
    let (_, sb_a, _) = signin(&h.app, "a@test.local", "testpass123").await;
    let token_a = sb_a["token"].as_str().unwrap().to_string();

    // User A creates a key.
    let req = bearer_req(
        "POST",
        "/api/v1/auths/api_keys",
        &token_a,
        Some(json!({"name": "a-key"})),
    );
    let created = body_json(send(&h.app, req).await).await;
    let key_id = created["id"].as_str().unwrap().to_string();

    // Provision user B directly (signup is disabled after the first admin).
    let uid_b = Uuid::now_v7();
    h.users
        .insert(UserRecord {
            id: uid_b,
            email: "b@test.local".into(),
            name: "B".into(),
            role: "user".into(),
            profile_image_url: None,
        })
        .await;
    let hash = passwords::hash_password("testpass123").unwrap();
    h.credentials.upsert_credential(uid_b, &hash).await.unwrap();
    let (_, sb_b, _) = signin(&h.app, "b@test.local", "testpass123").await;
    let token_b = sb_b["token"].as_str().unwrap().to_string();

    // B cannot revoke A's key (invisible -> 404).
    let req = bearer_req(
        "DELETE",
        &format!("/api/v1/auths/api_keys/{key_id}"),
        &token_b,
        None,
    );
    let resp = send(&h.app, req).await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    // A's key still works.
    let req = bearer_req("GET", "/api/v1/auths/api_keys", &token_a, None);
    let list = body_json(send(&h.app, req).await).await;
    assert_eq!(list["keys"].as_array().unwrap().len(), 1);
}

// ── Test 6: expired key + signin negatives ───────────────────────────────

#[tokio::test]
async fn expired_api_key_rejected() {
    let h = harness();
    signup(&h.app, "a@test.local").await;
    let (_, sb, _) = signin(&h.app, "a@test.local", "testpass123").await;
    let uid = Uuid::parse_str(sb["id"].as_str().unwrap()).unwrap();

    let raw_key = format!("sk-{}", "x".repeat(48));
    h.api_keys
        .insert(ApiKeyRecord {
            id: Uuid::now_v7(),
            user_id: uid,
            key_hash: sha256_hex(&raw_key),
            hint: None,
            name: Some("expired".into()),
            expires_at: Some(Utc::now() - Duration::seconds(60)),
            last_used_at: None,
            revoked_at: None,
            created_at: Utc::now(),
        })
        .await;

    let req = bearer_req("GET", "/api/v1/auths/me", &raw_key, None);
    let resp = send(&h.app, req).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn signin_unknown_user_and_wrong_password() {
    let h = harness();
    signup(&h.app, "a@test.local").await;

    let (st, body, _) = signin(&h.app, "nobody@test.local", "testpass123").await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"], "Invalid email or password.");

    let (st, body, _) = signin(&h.app, "a@test.local", "wrongpassword").await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"], "Invalid email or password.");
}

#[tokio::test]
async fn me_requires_auth() {
    let h = harness();
    let req = json_req("GET", "/api/v1/auths/me", json!({}));
    let resp = send(&h.app, req).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

// ── Password change invalidates sessions ─────────────────────────────────

#[tokio::test]
async fn password_change_invalidates_old_sessions() {
    let h = harness();
    signup(&h.app, "a@test.local").await;
    let (_, sb, _) = signin(&h.app, "a@test.local", "testpass123").await;
    let old_token = sb["token"].as_str().unwrap().to_string();

    // Change the password with the current one.
    let req = bearer_req(
        "POST",
        "/api/v1/auths/password/change",
        &old_token,
        Some(json!({"current": "testpass123", "new": "newpass456"})),
    );
    let resp = send(&h.app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["status"], "ok");

    // The old session token is now invalid (credential version bumped).
    let req = bearer_req("GET", "/api/v1/auths/me", &old_token, None);
    let resp = send(&h.app, req).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // Old password no longer signs in; new one does.
    let (st, _, _) = signin(&h.app, "a@test.local", "testpass123").await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, _, _) = signin(&h.app, "a@test.local", "newpass456").await;
    assert_eq!(st, StatusCode::OK);
}

#[tokio::test]
async fn password_change_wrong_current_rejected() {
    let h = harness();
    signup(&h.app, "a@test.local").await;
    let (_, sb, _) = signin(&h.app, "a@test.local", "testpass123").await;
    let token = sb["token"].as_str().unwrap();
    let req = bearer_req(
        "POST",
        "/api/v1/auths/password/change",
        token,
        Some(json!({"current": "wrong", "new": "newpass456"})),
    );
    let resp = send(&h.app, req).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}
