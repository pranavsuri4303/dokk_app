//! Wire-shape tests: `list_users`, `get_user`, `delete_user`, `update_user` (R4).

use std::sync::Arc;

use serde_json::json;

use crate::auth::AuthSource;
use crate::mock::{BodyKind, MockTransport};
use crate::transport::HttpMethod;

use crate::resources::users::core::UsersResource;
use crate::resources::users::types::{UserListQuery, UserRow, UserUpdateForm};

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

// ── list_users ───────────────────────────────────────────────────────────────

#[tokio::test]
async fn list_users_get_trailing_slash() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/users/",
        200,
        json!({ "users": [], "total": 0 }),
    );
    let res = resource(mock.clone())
        .list_users(&UserListQuery::default())
        .await
        .unwrap();
    assert_eq!(res.total, 0);
    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/users/");
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

#[tokio::test]
async fn list_users_encodes_query_params() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/users/?query=alice&order_by=name&direction=asc&page=2&role=admin&archived=false",
        200,
        json!({ "users": [], "total": 0 }),
    );
    resource(mock.clone())
        .list_users(&UserListQuery {
            query: Some("alice"),
            order_by: Some("name"),
            direction: Some("asc"),
            page: Some(2),
            role: Some("admin"),
            group_id: None,
            archived: Some(false),
        })
        .await
        .unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].path, "/api/v1/users/");
    assert!(calls[0]
        .query
        .iter()
        .any(|(k, v)| k == "query" && v == "alice"));
    assert!(calls[0]
        .query
        .iter()
        .any(|(k, v)| k == "order_by" && v == "name"));
    assert!(calls[0]
        .query
        .iter()
        .any(|(k, v)| k == "direction" && v == "asc"));
    assert!(calls[0].query.iter().any(|(k, v)| k == "page" && v == "2"));
    assert!(calls[0]
        .query
        .iter()
        .any(|(k, v)| k == "role" && v == "admin"));
    assert!(calls[0]
        .query
        .iter()
        .any(|(k, v)| k == "archived" && v == "false"));
}

#[tokio::test]
async fn list_users_archived_true_encodes_correctly() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/users/?archived=true",
        200,
        json!({ "users": [], "total": 0 }),
    );
    resource(mock.clone())
        .list_users(&UserListQuery {
            archived: Some(true),
            ..Default::default()
        })
        .await
        .unwrap();
    let calls = mock.calls();
    assert!(calls[0]
        .query
        .iter()
        .any(|(k, v)| k == "archived" && v == "true"));
}

#[tokio::test]
async fn list_users_deserializes_response() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/users/",
        200,
        json!({
            "users": [{
                "id": USER_A,
                "email": "alice@example.test",
                "name": "Alice",
                "role": "admin",
                "profile_image_url": "/static/avatar.png",
                "archived_at": null,
                "group_ids": [],
                "team_ids": []
            }],
            "total": 1
        }),
    );
    let res = resource(mock.clone())
        .list_users(&UserListQuery::default())
        .await
        .unwrap();
    assert_eq!(res.total, 1);
    let entry = &res.users[0];
    assert_eq!(entry.user.id, USER_A);
    assert_eq!(entry.user.role, "admin");
    assert_eq!(entry.user.archived_at, None);
    assert_eq!(entry.group_ids.len(), 0);
}

#[tokio::test]
async fn list_users_archived_at_is_unix_seconds() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/users/",
        200,
        json!({
            "users": [{
                "id": USER_A,
                "email": "a@example.test",
                "name": "A",
                "role": "user",
                "profile_image_url": null,
                "archived_at": 1_700_000_000_i64,
                "group_ids": [],
                "team_ids": []
            }],
            "total": 1
        }),
    );
    let res = resource(mock.clone())
        .list_users(&UserListQuery::default())
        .await
        .unwrap();
    // archived_at is Unix SECONDS (not ms, not ns)
    assert_eq!(res.users[0].user.archived_at, Some(1_700_000_000_i64));
}

// ── get_user ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn get_user_uses_path_param() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/users/{USER_A}"),
        200,
        row_json(USER_A, false),
    );
    let user = resource(mock.clone()).get_user(USER_A).await.unwrap();
    assert_eq!(user.id, USER_A);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, format!("/api/v1/users/{USER_A}"));
    assert_eq!(calls[0].body_kind, BodyKind::Empty);
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

#[tokio::test]
async fn get_user_deserializes_archived_at_seconds() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/users/{USER_B}"),
        200,
        row_json(USER_B, true),
    );
    let user = resource(mock.clone()).get_user(USER_B).await.unwrap();
    // archived_at must be SECONDS (1_700_000_000), not ms/ns
    assert_eq!(user.archived_at, Some(1_700_000_000_i64));
}

// ── delete_user ───────────────────────────────────────────────────────────────

#[tokio::test]
async fn delete_user_sends_delete_method() {
    let mock = Arc::new(MockTransport::new());
    mock.canned_raw(
        HttpMethod::Delete,
        &format!("/api/v1/users/{USER_A}"),
        200,
        "true",
    );
    let ok = resource(mock.clone()).delete_user(USER_A).await.unwrap();
    assert!(ok);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Delete);
    assert_eq!(calls[0].path, format!("/api/v1/users/{USER_A}"));
    assert_eq!(calls[0].body_kind, BodyKind::Empty);
}

// ── update_user ───────────────────────────────────────────────────────────────

#[tokio::test]
async fn update_user_post_to_update_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/users/{USER_A}/update"),
        200,
        row_json(USER_A, false),
    );
    let form = UserUpdateForm {
        name: Some("New Name".into()),
        role: Some("admin".into()),
        ..Default::default()
    };
    let user = resource(mock.clone())
        .update_user(USER_A, &form)
        .await
        .unwrap();
    assert_eq!(user.id, USER_A);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, format!("/api/v1/users/{USER_A}/update"));
    assert_eq!(calls[0].body_kind, BodyKind::Json);
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["name"], "New Name");
    assert_eq!(body["role"], "admin");
    // Unset fields must be absent (skip_serializing_if)
    assert!(body.get("email").is_none());
    assert!(body.get("password").is_none());
}

#[tokio::test]
async fn update_user_all_fields_serialized_when_set() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/users/{USER_A}/update"),
        200,
        row_json(USER_A, false),
    );
    let form = UserUpdateForm {
        role: Some("user".into()),
        name: Some("Bob".into()),
        email: Some("bob@example.test".into()),
        profile_image_url: Some("/img/bob.png".into()),
        password: Some("s3cr3t!1A".into()),
    };
    resource(mock.clone())
        .update_user(USER_A, &form)
        .await
        .unwrap();
    let body = mock.calls()[0].body.clone().unwrap();
    assert_eq!(body["role"], "user");
    assert_eq!(body["name"], "Bob");
    assert_eq!(body["email"], "bob@example.test");
    assert_eq!(body["profile_image_url"], "/img/bob.png");
    assert_eq!(body["password"], "s3cr3t!1A");
}

// ── serde round-trips ─────────────────────────────────────────────────────────

#[test]
fn user_row_archived_at_roundtrips_as_seconds() {
    let row = UserRow {
        id: USER_A.into(),
        email: "a@example.test".into(),
        name: "A".into(),
        role: "user".into(),
        profile_image_url: None,
        archived_at: Some(1_700_000_000),
    };
    let v = serde_json::to_value(&row).unwrap();
    assert_eq!(v["archived_at"], 1_700_000_000_i64);
    let back: UserRow = serde_json::from_value(v).unwrap();
    assert_eq!(back.archived_at, Some(1_700_000_000_i64));
}

#[test]
fn user_update_form_skips_none_fields() {
    let form = UserUpdateForm {
        name: Some("X".into()),
        ..Default::default()
    };
    let v = serde_json::to_value(&form).unwrap();
    assert_eq!(v["name"], "X");
    assert!(v.get("role").is_none());
    assert!(v.get("email").is_none());
    assert!(v.get("profile_image_url").is_none());
    assert!(v.get("password").is_none());
}
