#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::unwrap_used,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::doc_markdown
)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use axum::http::StatusCode;
use axum::Router;
use chrono::Utc;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::app::{build_router, AppState, StoreSet};
use crate::auth::flow_tests::{bearer_req, send, signin, signup};
use crate::infra::{
    MockAccessGrantStore, MockApiKeyStore, MockChatStore, MockConfigStore, MockConnectionStore,
    MockCredentialStore, MockFileStore, MockFolderStore, MockGroupStore, MockKnowledgeChunkStore,
    MockKnowledgeStore, MockMessageStore, MockModelStore, MockPinStore, MockPromptStore,
    MockRealtimeHandle, MockSessionStore, MockToolServerStore, MockUserStore,
};
use crate::knowledge::embedder::{install_test_embedder, DeterministicEmbedder};
use crate::store::groups::{GroupRecord, GroupStore};
use crate::store::UserStore;

const TEST_SECRET: &str = "test-secret-key-for-jwt-encoding-at-least-256-bits-long!!";

pub(crate) struct KnowledgeHarness {
    pub(crate) app: Router,
    pub(crate) users: Arc<MockUserStore>,
    pub(crate) groups: Arc<MockGroupStore>,
    pub(crate) chunks: Arc<MockKnowledgeChunkStore>,
    pub(crate) files: Arc<MockFileStore>,
    pub(crate) signup_enabled: Arc<AtomicBool>,
}

pub(crate) fn knowledge_harness() -> KnowledgeHarness {
    install_test_embedder(Arc::new(DeterministicEmbedder));
    let signup_enabled = Arc::new(AtomicBool::new(true));
    let users = Arc::new(MockUserStore::default());
    let grants = Arc::new(MockAccessGrantStore::default());
    let groups = Arc::new(MockGroupStore::default());
    let knowledge = Arc::new(MockKnowledgeStore::new(grants.clone()));
    let chunks = Arc::new(MockKnowledgeChunkStore::default());
    let files = Arc::new(MockFileStore::default());
    let configs = Arc::new(MockConfigStore::default());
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
            prompts: Arc::new(MockPromptStore::default()),
            tools: Arc::new(MockToolServerStore::default()),
            files: files.clone(),
            connections: Arc::new(MockConnectionStore::default()),
            configs: configs.clone(),
            groups: groups.clone(),
            access_grants: grants.clone(),
            realtime: Arc::new(MockRealtimeHandle::default()),
            session_events: Arc::new(crate::infra::MockEventLogStore::default()),
            approvals: Arc::new(crate::infra::MockApprovalStore::default()),
            mcp: Arc::new(crate::infra::MockMcpServerStore::default()),
            workspaces: Arc::new(crate::infra::MockWorkspaceStore::default()),
            search: Arc::new(crate::infra::MockSessionSearchStore::default()),
            compactions: Arc::new(crate::infra::MockCompactionStore::default()),
            aux_models: Arc::new(crate::infra::MockAuxModelStore::default()),
            knowledge: knowledge.clone(),
            knowledge_chunks: chunks.clone(),
        }),
        jwt_secret: TEST_SECRET.into(),
        default_user_role: "pending".into(),
        signup_enabled: signup_enabled.clone(),
        openai_provider: None,
        ollama_provider: None,
    };
    KnowledgeHarness {
        app: build_router(state),
        users,
        groups,
        chunks,
        files,
        signup_enabled,
    }
}

pub(crate) async fn signup_user(h: &KnowledgeHarness, email: &str) -> (Uuid, String) {
    h.signup_enabled.store(true, Ordering::SeqCst);
    let (status, _, _) = signup(&h.app, email).await;
    assert_eq!(status, StatusCode::OK);
    let (status, body, _) = signin(&h.app, email, "testpass123").await;
    assert_eq!(status, StatusCode::OK);
    let id = body["id"].as_str().unwrap().parse::<Uuid>().unwrap();
    (id, body["token"].as_str().unwrap().to_string())
}

/// First signup is admin; later signups are promoted to a verified `user`.
pub(crate) async fn verified_user(h: &KnowledgeHarness, email: &str) -> (Uuid, String) {
    let (id, token) = signup_user(h, email).await;
    let user = h.users.get_user(id).await.unwrap().unwrap();
    if user.role == "pending" {
        h.users.update_user_role(id, "user").await.unwrap();
    }
    (id, token)
}

pub(crate) async fn call(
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

pub(crate) async fn get(app: &Router, path: &str, token: &str) -> (StatusCode, Value) {
    call(app, "GET", path, token, None).await
}

pub(crate) async fn post(
    app: &Router,
    path: &str,
    token: &str,
    body: Value,
) -> (StatusCode, Value) {
    call(app, "POST", path, token, Some(body)).await
}

pub(crate) async fn delete(app: &Router, path: &str, token: &str) -> (StatusCode, Value) {
    call(app, "DELETE", path, token, None).await
}

pub(crate) async fn create_kb(app: &Router, token: &str, body: Value) -> Value {
    let (status, created) = post(app, "/api/v1/knowledge/create", token, body).await;
    assert_eq!(status, StatusCode::OK, "create failed: {created}");
    created
}

#[tokio::test]
async fn knowledge_crud_list_search_and_shape_flow() {
    let h = knowledge_harness();
    let (admin_id, token) = signup_user(&h, "admin@test.local").await;
    let created = create_kb(
        &h.app,
        &token,
        json!({
            "name": "Docs",
            "description": "Team docs",
            "access_grants": [{"principal_type": "user", "principal_id": "*", "permission": "read"}],
            "meta": {"max_file_count": 4}
        }),
    )
    .await;
    let id = created["id"].as_str().unwrap().to_string();
    assert_eq!(created["user_id"], admin_id.to_string());
    assert_eq!(created["name"], "Docs");
    assert_eq!(created["description"], "Team docs");
    assert_eq!(created["meta"]["max_file_count"], 4);
    assert!(created["files"].is_null());
    assert!(created["created_at"].is_i64());
    assert!(created["updated_at"].is_i64());
    assert_eq!(created["access_grants"].as_array().unwrap().len(), 1);

    let (status, list) = get(&h.app, "/api/v1/knowledge/", &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["total"], 1);
    let item = &list["items"][0];
    assert_eq!(item["id"], id);
    assert_eq!(item["user"]["email"], "admin@test.local");
    assert_eq!(item["user"]["role"], "admin");
    assert_eq!(item["file_count"], 0);
    assert_eq!(item["write_access"], true);

    let (status, got) = get(&h.app, &format!("/api/v1/knowledge/{id}"), &token).await;
    assert_eq!(status, StatusCode::OK);
    assert!(got["files"].is_null());
    assert_eq!(got["write_access"], true);

    let (status, updated) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/update"),
        &token,
        json!({"name": "Docs 2", "description": "d2", "meta": {"max_file_size": 2}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["name"], "Docs 2");
    assert_eq!(updated["meta"]["max_file_count"], 4);
    assert_eq!(updated["meta"]["max_file_size"], 2);
    assert!(updated["files"].as_array().unwrap().is_empty());
    assert_eq!(updated["write_access"], false);

    let (status, access) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/access/update"),
        &token,
        json!({"access_grants": [
            {"principal_type": "team", "principal_id": "x", "permission": "read"},
            {"principal_type": "user", "principal_id": "*", "permission": "read"}
        ]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(access["access_grants"].as_array().unwrap().len(), 1);
    assert_eq!(access["access_grants"][0]["principal_type"], "user");

    let (status, found) = get(
        &h.app,
        "/api/v1/knowledge/search?query=Docs&order_by=name&direction=asc",
        &token,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(found["total"], 1);

    let too_many = "owner_ids=abc&".repeat(51);
    let (status, _) = get(
        &h.app,
        &format!("/api/v1/knowledge/search?{too_many}"),
        &token,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let (status, owners) = get(&h.app, "/api/v1/knowledge/owners", &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(owners[0]["id"], admin_id.to_string());
    assert_eq!(owners[0]["name"], "Test User");

    let (status, deleted) = delete(&h.app, &format!("/api/v1/knowledge/{id}/delete"), &token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(deleted, true);
    let (status, _) = get(&h.app, &format!("/api/v1/knowledge/{id}"), &token).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = get(
        &h.app,
        &format!("/api/v1/knowledge/{id}/files/pending"),
        &token,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
    let (status, _) = post(&h.app, "/api/v1/knowledge/reindex", &token, json!({})).await;
    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
    let (status, _) = get(&h.app, "/api/v1/knowledge/external/connections", &token).await;
    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
}

#[tokio::test]
async fn knowledge_sharing_authorization_and_negatives_flow() {
    let h = knowledge_harness();
    let (admin_id, admin) = signup_user(&h, "admin@test.local").await;
    let (member_id, member) = verified_user(&h, "member@test.local").await;

    // Non-admins need workspace.knowledge permission (default false).
    let (status, _) = post(
        &h.app,
        "/api/v1/knowledge/create",
        &member,
        json!({"name": "Mine", "description": "d"}),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Unauthenticated requests are rejected.
    let resp = send(
        &h.app,
        axum::http::Request::builder()
            .method("GET")
            .uri("/api/v1/knowledge/")
            .body(axum::body::Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    let kb = create_kb(
        &h.app,
        &admin,
        json!({"name": "Shared", "description": "d"}),
    )
    .await;
    let id = kb["id"].as_str().unwrap().to_string();

    // No grant yet: member cannot read or list it.
    let (status, _) = get(&h.app, &format!("/api/v1/knowledge/{id}"), &member).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (_, member_list) = get(&h.app, "/api/v1/knowledge/", &member).await;
    assert_eq!(member_list["total"], 0);

    // Read grant: member sees it but cannot write.
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/access/update"),
        &admin,
        json!({"access_grants": [
            {"principal_type": "user", "principal_id": member_id.to_string(), "permission": "read"}
        ]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, got) = get(&h.app, &format!("/api/v1/knowledge/{id}"), &member).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(got["write_access"], false);
    let (_, member_list) = get(&h.app, "/api/v1/knowledge/", &member).await;
    assert_eq!(member_list["total"], 1);
    assert_eq!(member_list["items"][0]["write_access"], false);
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/update"),
        &member,
        json!({"name": "Hack", "description": "d"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/access/update"),
        &member,
        json!({"access_grants": []}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Write grant: member can rename, but meta changes stay owner/admin-only (403).
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/access/update"),
        &admin,
        json!({"access_grants": [
            {"principal_type": "user", "principal_id": member_id.to_string(), "permission": "write"}
        ]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, renamed) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/update"),
        &member,
        json!({"name": "Renamed", "description": "d"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(renamed["name"], "Renamed");
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/update"),
        &member,
        json!({"name": "Renamed", "description": "d", "meta": {"max_file_count": 1}}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Group grant: effective membership (direct) exposes the KB.
    let group_id = Uuid::now_v7();
    let now = Utc::now();
    h.groups
        .create_group(GroupRecord {
            id: group_id,
            parent_group_id: None,
            user_id: admin_id,
            name: "readers".into(),
            description: String::new(),
            permissions: None,
            created_at: now,
            updated_at: now,
        })
        .await
        .unwrap();
    h.groups.add_members(group_id, &[member_id]).await.unwrap();
    let gkb = create_kb(
        &h.app,
        &admin,
        json!({
            "name": "Group KB",
            "description": "d",
            "access_grants": [{"principal_type": "group", "principal_id": group_id.to_string(), "permission": "read"}]
        }),
    )
    .await;
    let gid = gkb["id"].as_str().unwrap().to_string();
    let (status, _) = get(&h.app, &format!("/api/v1/knowledge/{gid}"), &member).await;
    assert_eq!(status, StatusCode::OK);

    // Public read grant exposes the KB to any verified user.
    let (_, outsider) = verified_user(&h, "outsider@test.local").await;
    let pkb = create_kb(
        &h.app,
        &admin,
        json!({
            "name": "Public KB",
            "description": "d",
            "access_grants": [{"principal_type": "anyone", "principal_id": "*", "permission": "read"}]
        }),
    )
    .await;
    let pid = pkb["id"].as_str().unwrap().to_string();
    let (status, pgot) = get(&h.app, &format!("/api/v1/knowledge/{pid}"), &outsider).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(pgot["write_access"], false);

    // Unknown ids and malformed ids.
    let (status, _) = get(
        &h.app,
        &format!("/api/v1/knowledge/{}", Uuid::now_v7()),
        &admin,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = get(&h.app, "/api/v1/knowledge/not-a-uuid", &admin).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = post(
        &h.app,
        "/api/v1/knowledge/not-a-uuid/update",
        &admin,
        json!({"name": "x", "description": "d"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
