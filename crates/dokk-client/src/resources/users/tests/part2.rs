//! Wire-shape tests: `archive_user`, `restore_user`, admin config, serde (R4).

use std::sync::Arc;

use serde_json::json;

use crate::auth::AuthSource;
use crate::mock::{BodyKind, MockTransport};
use crate::transport::HttpMethod;

use crate::resources::users::core::UsersResource;
use crate::resources::users::types::{UserAdminConfig, UserListEntry, UserListResponse};

use super::{USER_A, USER_B};

fn row_json(id: &str, archived: bool) -> serde_json::Value {
    json!({
        "id": id,
        "email": format!("{id}@example.test"),
        "name": "Test User",
        "role": "user",
        "profile_image_url": null,
        "archived_at": if archived { json!(1_700_000_000_i64) } else { json!(null) }
    })
}

fn resource(mock: Arc<MockTransport>) -> UsersResource {
    UsersResource::new(mock, AuthSource::Anonymous)
}

// ── archive_user ──────────────────────────────────────────────────────────────

#[tokio::test]
async fn archive_user_post_to_archive_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/users/{USER_A}/archive"),
        200,
        row_json(USER_A, true),
    );
    let user = resource(mock.clone()).archive_user(USER_A).await.unwrap();
    assert_eq!(user.archived_at, Some(1_700_000_000_i64));
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, format!("/api/v1/users/{USER_A}/archive"));
    assert_eq!(calls[0].body_kind, BodyKind::Empty);
}

// ── restore_user ──────────────────────────────────────────────────────────────

#[tokio::test]
async fn restore_user_post_to_restore_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/users/{USER_A}/restore"),
        200,
        row_json(USER_A, false),
    );
    let user = resource(mock.clone()).restore_user(USER_A).await.unwrap();
    assert_eq!(user.archived_at, None);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, format!("/api/v1/users/{USER_A}/restore"));
    assert_eq!(calls[0].body_kind, BodyKind::Empty);
}

// ── get_admin_config ──────────────────────────────────────────────────────────

#[tokio::test]
async fn get_admin_config_path_and_method() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/auths/admin/config",
        200,
        json!({
            "SHOW_ADMIN_DETAILS": true,
            "ADMIN_EMAIL": null,
            "WEBUI_URL": "",
            "ENABLE_LOGIN_FORM": true,
            "ENABLE_SIGNUP": true,
            "DEFAULT_USER_ROLE": "pending",
            "ENABLE_FOLDERS": true
        }),
    );
    let cfg = resource(mock.clone()).get_admin_config().await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/auths/admin/config");
    assert_eq!(calls[0].body_kind, BodyKind::Empty);
    assert_eq!(cfg.show_admin_details, Some(true));
    assert_eq!(cfg.enable_signup, Some(true));
    assert_eq!(cfg.default_user_role.as_deref(), Some("pending"));
    assert_eq!(cfg.webui_url.as_deref(), Some(""));
    // sessions_revoked defaults to false (absent in GET response)
    assert!(!cfg.sessions_revoked);
}

// ── update_admin_config ───────────────────────────────────────────────────────

#[tokio::test]
async fn update_admin_config_post_with_field_spellings() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/auths/admin/config",
        200,
        json!({
            "SHOW_ADMIN_DETAILS": true,
            "ADMIN_EMAIL": null,
            "WEBUI_URL": "https://example.test",
            "ENABLE_LOGIN_FORM": true,
            "ENABLE_SIGNUP": false,
            "DEFAULT_USER_ROLE": "user",
            "ENABLE_FOLDERS": true,
            "sessions_revoked": false
        }),
    );
    let form = UserAdminConfig {
        enable_signup: Some(false),
        webui_url: Some("https://example.test".into()),
        default_user_role: Some("user".into()),
        ..Default::default()
    };
    let cfg = resource(mock.clone())
        .update_admin_config(&form)
        .await
        .unwrap();
    assert!(!cfg.sessions_revoked);
    assert_eq!(cfg.enable_signup, Some(false));
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, "/api/v1/auths/admin/config");
    assert_eq!(calls[0].body_kind, BodyKind::Json);
    let body = calls[0].body.as_ref().unwrap();
    // Wire field spellings must match the contract (SCREAMING_SNAKE_CASE)
    assert_eq!(body["ENABLE_SIGNUP"], false);
    assert_eq!(body["WEBUI_URL"], "https://example.test");
    assert_eq!(body["DEFAULT_USER_ROLE"], "user");
    // Unset fields omitted (skip_serializing_if)
    assert!(body.get("SHOW_ADMIN_DETAILS").is_none());
    assert!(body.get("ENABLE_FOLDERS").is_none());
}

#[tokio::test]
async fn update_admin_config_response_includes_sessions_revoked_false() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/auths/admin/config",
        200,
        json!({
            "ENABLE_SIGNUP": true,
            "DEFAULT_USER_ROLE": "pending",
            "ENABLE_FOLDERS": true,
            "sessions_revoked": false
        }),
    );
    let cfg = resource(mock.clone())
        .update_admin_config(&UserAdminConfig::default())
        .await
        .unwrap();
    // POST response always includes sessions_revoked: false (no MFA in Dokk)
    assert!(!cfg.sessions_revoked);
}

// ── serde round-trips ─────────────────────────────────────────────────────────

#[test]
fn user_list_entry_flattens_user_fields() {
    let v = json!({
        "id": USER_A,
        "email": "a@example.test",
        "name": "A",
        "role": "user",
        "profile_image_url": null,
        "archived_at": null,
        "group_ids": ["grp-1"],
        "team_ids": []
    });
    let entry: UserListEntry = serde_json::from_value(v).unwrap();
    assert_eq!(entry.user.id, USER_A);
    assert_eq!(entry.group_ids, vec!["grp-1"]);
    assert_eq!(entry.team_ids.len(), 0);
}

#[test]
fn user_list_response_total_field() {
    let v = json!({ "users": [], "total": 42 });
    let r: UserListResponse = serde_json::from_value(v).unwrap();
    assert_eq!(r.total, 42);
    assert_eq!(r.users.len(), 0);
}

#[test]
fn admin_config_uses_screaming_snake_wire_names() {
    let cfg = UserAdminConfig {
        enable_signup: Some(true),
        default_user_role: Some("pending".into()),
        ..Default::default()
    };
    let v = serde_json::to_value(&cfg).unwrap();
    assert!(v.get("ENABLE_SIGNUP").is_some());
    assert!(v.get("DEFAULT_USER_ROLE").is_some());
    // snake_case aliases must NOT appear
    assert!(v.get("enable_signup").is_none());
}

#[test]
fn admin_config_sessions_revoked_defaults_false() {
    // GET response omits sessions_revoked; serde default must supply false
    let v = json!({ "ENABLE_SIGNUP": true });
    let cfg: UserAdminConfig = serde_json::from_value(v).unwrap();
    assert!(!cfg.sessions_revoked);
}

// Ensure USER_B is used (suppresses unused-constant lint via test reference)
#[test]
fn constants_are_distinct() {
    assert_ne!(USER_A, USER_B);
}
