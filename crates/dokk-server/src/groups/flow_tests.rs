#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::doc_markdown,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use axum::http::StatusCode;
use axum::Router;
use chrono::Utc;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::app::{build_router, AppState, StoreSet};
use crate::auth::flow_tests::{bearer_req, json_req, send, signin, signup, TEST_SECRET};
use crate::infra::{
    MockAccessGrantStore, MockApiKeyStore, MockChatStore, MockCredentialStore, MockFolderStore,
    MockGroupStore, MockMessageStore, MockModelStore, MockPinStore, MockSessionStore,
    MockUserStore,
};
use crate::store::access_grants::AccessGrantInput;
use crate::store::{AccessGrantStore, UserStore};

struct Harness {
    app: Router,
    users: Arc<MockUserStore>,
    grants: Arc<MockAccessGrantStore>,
    signup_enabled: Arc<AtomicBool>,
}

fn harness() -> Harness {
    let users = Arc::new(MockUserStore::default());
    let grants = Arc::new(MockAccessGrantStore::default());
    let signup_enabled = Arc::new(AtomicBool::new(true));
    let state = AppState {
        stores: Arc::new(StoreSet {
            users: users.clone(),
            credentials: Arc::new(MockCredentialStore::default()),
            sessions: Arc::new(MockSessionStore::default()),
            api_keys: Arc::new(MockApiKeyStore::default()),
            chats: Arc::new(MockChatStore::default()),
            folders: Arc::new(MockFolderStore::default()),
            messages: Arc::new(MockMessageStore::default()),
            models: Arc::new(MockModelStore::default()),
            pins: Arc::new(MockPinStore::default()),
            groups: Arc::new(MockGroupStore::default()),
            access_grants: grants.clone(),
            knowledge: Arc::new(crate::infra::MockKnowledgeStore::new(grants.clone())),
            knowledge_chunks: Arc::new(crate::infra::MockKnowledgeChunkStore::default()),
            files: Arc::new(crate::infra::MockFileStore::default()),
            connections: Arc::new(crate::infra::MockConnectionStore::default()),
            configs: Arc::new(crate::infra::MockConfigStore::default()),
            realtime: Arc::new(crate::infra::MockRealtimeHandle::default()),
            session_events: Arc::new(crate::infra::MockEventLogStore::default()),
            approvals: Arc::new(crate::infra::MockApprovalStore::default()),
            mcp: Arc::new(crate::infra::MockMcpServerStore::default()),
            workspaces: Arc::new(crate::infra::MockWorkspaceStore::default()),
            search: Arc::new(crate::infra::MockSessionSearchStore::default()),
            compactions: Arc::new(crate::infra::MockCompactionStore::default()),
            aux_models: Arc::new(crate::infra::MockAuxModelStore::default()),
            prompts: Arc::new(crate::infra::MockPromptStore::default()),
            tools: Arc::new(crate::infra::MockToolServerStore::default()),
        }),
        jwt_secret: TEST_SECRET.into(),
        default_user_role: "pending".into(),
        signup_enabled: signup_enabled.clone(),
        openai_provider: None,
        ollama_provider: None,
    };
    Harness {
        app: build_router(state),
        users,
        grants,
        signup_enabled,
    }
}

async fn signup_user(h: &Harness, email: &str) -> (Uuid, String) {
    h.signup_enabled.store(true, Ordering::SeqCst);
    signup(&h.app, email).await;
    let (_, body, _) = signin(&h.app, email, "testpass123").await;
    let id = body["id"].as_str().unwrap().parse::<Uuid>().unwrap();
    (id, body["token"].as_str().unwrap().to_string())
}

/// First user becomes admin; second is promoted to a verified (role=user).
async fn admin_and_member(h: &Harness) -> (String, Uuid, String) {
    let (_, admin_token) = signup_user(h, "admin@test.local").await;
    let (member_id, member_token) = signup_user(h, "member@test.local").await;
    h.users.update_user_role(member_id, "user").await.unwrap();
    (admin_token, member_id, member_token)
}

async fn call(
    app: &Router,
    method: &str,
    path: &str,
    token: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let resp = send(app, bearer_req(method, path, token, body)).await;
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 128 * 1024)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn get(app: &Router, path: &str, token: &str) -> (StatusCode, Value) {
    call(app, "GET", path, token, None).await
}

async fn post(app: &Router, path: &str, token: &str, body: Value) -> (StatusCode, Value) {
    call(app, "POST", path, token, Some(body)).await
}

async fn delete(app: &Router, path: &str, token: &str) -> (StatusCode, Value) {
    call(app, "DELETE", path, token, None).await
}

async fn create_group(app: &Router, token: &str, body: Value) -> Value {
    let (status, value) = post(app, "/api/v1/groups/create", token, body).await;
    assert_eq!(status, StatusCode::OK);
    value
}

async fn update_group(app: &Router, token: &str, id: &str, body: Value) -> (StatusCode, Value) {
    post(app, &format!("/api/v1/groups/id/{id}/update"), token, body).await
}

fn expect_keys(value: &Value, expected: &str) {
    let mut want: Vec<&str> = expected.split_whitespace().collect();
    want.sort_unstable();
    let mut got: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    got.sort_unstable();
    assert_eq!(got, want);
}

const GROUP_KEYS: &str = "id user_id parent_group_id name description permissions data meta member_count created_at updated_at";
const INFO_KEYS: &str =
    "id user_id parent_group_id name description member_count created_at updated_at";

#[tokio::test]
async fn group_crud_contract_flow() {
    let h = harness();
    let (admin_id, token) = signup_user(&h, "admin@test.local").await;
    let before = Utc::now().timestamp();
    let body =
        json!({"name": " Engineering ", "description": "Core team", "permissions": {"chat": true}});
    let created = create_group(&h.app, &token, body).await;
    expect_keys(&created, GROUP_KEYS);
    assert_eq!(created["name"], "Engineering");
    assert_eq!(created["description"], "Core team");
    assert_eq!(created["user_id"], admin_id.to_string());
    assert_eq!(created["permissions"]["chat"], true);
    assert!(created["data"].is_null() && created["meta"].is_null());
    assert_eq!(created["member_count"], 0);
    let created_at = created["created_at"].as_i64().unwrap();
    assert!(created_at >= before);
    assert_eq!(created["updated_at"].as_i64().unwrap(), created_at);
    let gid = created["id"].as_str().unwrap().to_string();

    let (status, list) = get(&h.app, "/api/v1/groups/", &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().unwrap().len(), 1);
    expect_keys(&list[0], GROUP_KEYS);
    let got = get(&h.app, &format!("/api/v1/groups/id/{gid}"), &token).await;
    assert_eq!(got.0, StatusCode::OK);
    assert_eq!(got.1["id"], gid);
    let info = get(&h.app, &format!("/api/v1/groups/id/{gid}/info"), &token).await;
    assert_eq!(info.0, StatusCode::OK);
    expect_keys(&info.1, INFO_KEYS);
    assert_eq!(info.1["member_count"], 0);

    let patch = json!({"name": "Renamed", "description": "New", "permissions": {"a": 1}});
    let (status, updated) = update_group(&h.app, &token, &gid, patch).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["name"], "Renamed");
    assert_eq!(updated["permissions"]["a"], 1);

    let export = get(&h.app, &format!("/api/v1/groups/id/{gid}/export"), &token).await;
    assert_eq!(export.0, StatusCode::OK);
    expect_keys(&export.1, &format!("{GROUP_KEYS} user_ids"));
    assert_eq!(export.1["user_ids"], json!([]));

    let del_url = format!("/api/v1/groups/id/{gid}/delete");
    let (status, deleted) = delete(&h.app, &del_url, &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(deleted, true);
    assert_eq!(
        get(&h.app, &format!("/api/v1/groups/id/{gid}"), &token)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        delete(&h.app, &del_url, &token).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn group_membership_flow() {
    let h = harness();
    let (admin_token, member_id, member_token) = admin_and_member(&h).await;
    let (outsider_id, outsider_token) = signup_user(&h, "outsider@test.local").await;
    h.users.update_user_role(outsider_id, "user").await.unwrap();
    let group = create_group(
        &h.app,
        &admin_token,
        json!({"name": "Team", "description": ""}),
    )
    .await;
    let gid = group["id"].as_str().unwrap().to_string();
    let add_url = format!("/api/v1/groups/id/{gid}/users/add");

    let body = json!({"user_ids": [member_id.to_string(), Uuid::now_v7().to_string()]});
    let (status, added) = post(&h.app, &add_url, &admin_token, body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(added["member_count"], 1);
    let again = post(
        &h.app,
        &add_url,
        &admin_token,
        json!({"user_ids": [member_id.to_string()]}),
    )
    .await;
    assert_eq!(again.1["member_count"], 1);
    let export_path = format!("/api/v1/groups/id/{gid}/export");
    let export = get(&h.app, &export_path, &admin_token).await;
    assert_eq!(export.1["user_ids"], json!([member_id.to_string()]));

    let (_, member_list) = get(&h.app, "/api/v1/groups/", &member_token).await;
    assert_eq!(member_list.as_array().unwrap().len(), 1);
    assert_eq!(member_list[0]["id"], gid);
    let info_path = format!("/api/v1/groups/id/{gid}/info");
    let info = get(&h.app, &info_path, &member_token).await;
    assert_eq!(info.0, StatusCode::OK);
    let share_false = get(&h.app, "/api/v1/groups/?share=false", &member_token).await;
    assert!(share_false.1.as_array().unwrap().is_empty());

    let (_, outsider_list) = get(&h.app, "/api/v1/groups/", &outsider_token).await;
    assert!(outsider_list.as_array().unwrap().is_empty());
    let hidden = get(&h.app, &info_path, &outsider_token).await;
    assert_eq!(hidden.0, StatusCode::NOT_FOUND);

    let remove_url = format!("/api/v1/groups/id/{gid}/users/remove");
    let removed = post(
        &h.app,
        &remove_url,
        &admin_token,
        json!({"user_ids": [member_id.to_string()]}),
    )
    .await;
    assert_eq!(removed.1["member_count"], 0);
    let (_, member_list) = get(&h.app, "/api/v1/groups/", &member_token).await;
    assert!(member_list.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn group_hierarchy_and_inherited_membership_flow() {
    let h = harness();
    let (admin_token, member_id, member_token) = admin_and_member(&h).await;
    let parent = create_group(
        &h.app,
        &admin_token,
        json!({"name": "Parent", "description": ""}),
    )
    .await;
    let parent_id = parent["id"].as_str().unwrap().to_string();
    let child_body = json!({"name": "Child", "description": "", "parent_group_id": parent_id});
    let child = create_group(&h.app, &admin_token, child_body).await;
    let child_id = child["id"].as_str().unwrap().to_string();
    assert_eq!(child["parent_group_id"], parent_id);

    let null_parent = json!({"name": "Child", "description": "", "parent_group_id": null});
    let (status, rooted) = update_group(&h.app, &admin_token, &child_id, null_parent).await;
    assert_eq!(status, StatusCode::OK);
    assert!(rooted["parent_group_id"].is_null());
    let reparent = json!({"name": "Child", "description": "", "parent_group_id": parent_id});
    let reparented = update_group(&h.app, &admin_token, &child_id, reparent).await;
    assert_eq!(reparented.1["parent_group_id"], parent_id);
    let kept_body = json!({"name": "Child2", "description": ""});
    let kept = update_group(&h.app, &admin_token, &child_id, kept_body).await;
    assert_eq!(kept.1["parent_group_id"], parent_id);
    assert_eq!(kept.1["name"], "Child2");

    let cycle_body = json!({"name": "Parent", "description": "", "parent_group_id": child_id});
    let cycle = update_group(&h.app, &admin_token, &parent_id, cycle_body).await;
    assert_eq!(cycle.0, StatusCode::BAD_REQUEST);
    let unknown = Uuid::now_v7().to_string();
    let missing = json!({"name": "C", "description": "", "parent_group_id": unknown});
    let resp = update_group(&h.app, &admin_token, &child_id, missing).await;
    assert_eq!(resp.0, StatusCode::NOT_FOUND);
    let bad_parent = json!({"name": "X", "description": "", "parent_group_id": unknown});
    let resp = post(&h.app, "/api/v1/groups/create", &admin_token, bad_parent).await;
    assert_eq!(resp.0, StatusCode::NOT_FOUND);

    let add = format!("/api/v1/groups/id/{child_id}/users/add");
    let _ = post(
        &h.app,
        &add,
        &admin_token,
        json!({"user_ids": [member_id.to_string()]}),
    )
    .await;
    let (_, visible) = get(&h.app, "/api/v1/groups/", &member_token).await;
    assert_eq!(visible.as_array().unwrap().len(), 2);
    let parent_path = format!("/api/v1/groups/id/{parent_id}/info");
    let parent_info = get(&h.app, &parent_path, &member_token).await;
    assert_eq!(parent_info.0, StatusCode::OK);
    let unknown_path = format!("/api/v1/groups/id/{unknown}/info");
    let unknown_info = get(&h.app, &unknown_path, &member_token).await;
    assert_eq!(unknown_info.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn group_delete_promotes_children_and_clears_grants() {
    let h = harness();
    let (_, admin_token) = signup_user(&h, "admin@test.local").await;
    let root = create_group(
        &h.app,
        &admin_token,
        json!({"name": "Root", "description": ""}),
    )
    .await;
    let root_id = root["id"].as_str().unwrap().to_string();
    let mid_body = json!({"name": "Mid", "description": "", "parent_group_id": root_id});
    let mid = create_group(&h.app, &admin_token, mid_body).await;
    let mid_id = mid["id"].as_str().unwrap().to_string();
    let leaf_body = json!({"name": "Leaf", "description": "", "parent_group_id": mid_id});
    let leaf = create_group(&h.app, &admin_token, leaf_body).await;
    let leaf_id = leaf["id"].as_str().unwrap().to_string();

    let resource = Uuid::now_v7();
    let grant = |principal_type: &str, principal_id: String, permission: &str| AccessGrantInput {
        principal_type: principal_type.into(),
        principal_id,
        permission: permission.into(),
    };
    let grants = vec![
        grant("group", mid_id.clone(), "read"),
        grant("user", Uuid::now_v7().to_string(), "read"),
    ];
    h.grants
        .replace_grants("note", resource, grants)
        .await
        .unwrap();

    let del_url = format!("/api/v1/groups/id/{mid_id}/delete");
    let (status, deleted) = delete(&h.app, &del_url, &admin_token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(deleted, true);
    let promoted_path = format!("/api/v1/groups/id/{leaf_id}");
    let promoted = get(&h.app, &promoted_path, &admin_token).await;
    assert_eq!(promoted.1["parent_group_id"], root_id);
    let remaining = h.grants.list_grants("note", resource).await.unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].principal_type, "user");
}

#[tokio::test]
async fn group_authorization_and_validation_negatives() {
    let h = harness();
    let (admin_token, _, member_token) = admin_and_member(&h).await;
    let group = create_group(
        &h.app,
        &admin_token,
        json!({"name": "Secret", "description": ""}),
    )
    .await;
    let gid = group["id"].as_str().unwrap().to_string();
    let unauth = send(&h.app, json_req("GET", "/api/v1/groups/", json!({}))).await;
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    let create_body = json!({"name": "X", "description": ""});
    let denied = call(
        &h.app,
        "POST",
        "/api/v1/groups/create",
        &member_token,
        Some(create_body),
    )
    .await;
    assert_eq!(denied.0, StatusCode::FORBIDDEN);
    let checks = [
        (
            "POST",
            "/update",
            Some(json!({"name": "X", "description": ""})),
        ),
        ("POST", "/users/add", Some(json!({"user_ids": []}))),
        ("POST", "/users/remove", Some(json!({"user_ids": []}))),
        ("DELETE", "/delete", None),
        ("GET", "", None),
        ("GET", "/export", None),
        ("POST", "/users", Some(json!({}))),
        ("GET", "/preview", None),
        ("GET", "/members", None),
    ];
    for (method, suffix, body) in checks {
        let path = format!("/api/v1/groups/id/{gid}{suffix}");
        let (status, _) = call(&h.app, method, &path, &member_token, body).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} {path}");
    }
    for (method, suffix, body) in [
        ("POST", "/users", Some(json!({}))),
        ("GET", "/preview", None),
        ("GET", "/members", None),
    ] {
        let path = format!("/api/v1/groups/id/{gid}{suffix}");
        let (status, body) = call(&h.app, method, &path, &admin_token, body).await;
        assert_eq!(status, StatusCode::NOT_IMPLEMENTED, "{path}");
        assert!(body["error"].as_str().unwrap().contains("NotImplemented"));
    }

    let (_, pending_token) = signup_user(&h, "pending@test.local").await;
    let list = get(&h.app, "/api/v1/groups/", &pending_token).await;
    assert_eq!(list.0, StatusCode::UNAUTHORIZED);
    let info_path = format!("/api/v1/groups/id/{gid}/info");
    let info = get(&h.app, &info_path, &pending_token).await;
    assert_eq!(info.0, StatusCode::UNAUTHORIZED);

    for (body, want) in [
        (
            json!({"name": "   ", "description": ""}),
            StatusCode::BAD_REQUEST,
        ),
        (json!({"name": "X"}), StatusCode::UNPROCESSABLE_ENTITY),
        (
            json!({"name": "X", "description": "", "permissions": "nope"}),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let resp = post(&h.app, "/api/v1/groups/create", &admin_token, body).await;
        assert_eq!(resp.0, want, "{resp:?}");
    }
    let unknown = Uuid::now_v7().to_string();
    let patch = json!({"name": "X", "description": ""});
    let resp = update_group(&h.app, &admin_token, &unknown, patch).await;
    assert_eq!(resp.0, StatusCode::NOT_FOUND);
    let add_unknown = format!("/api/v1/groups/id/{unknown}/users/add");
    let resp = post(&h.app, &add_unknown, &admin_token, json!({})).await;
    assert_eq!(resp.0, StatusCode::NOT_FOUND);
    let add = format!("/api/v1/groups/id/{gid}/users/add");
    let bad_id = json!({"user_ids": ["not-a-uuid"]});
    let resp = post(&h.app, &add, &admin_token, bad_id).await;
    assert_eq!(resp.0, StatusCode::UNPROCESSABLE_ENTITY);
    let empty_add = post(&h.app, &add, &admin_token, json!({})).await;
    assert_eq!(empty_add.1["member_count"], 0);
}
