//! Users/admin handler contract tests and flow integration tests: oneshot
//! against the real auth router merged with the users router, mock stores,
//! admin-only authorization negatives, and PG-gated store coverage.

#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::too_many_lines
)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use serde_json::{json, Value};
use tokio::sync::Mutex as AsyncMutex;
use tower::ServiceExt;
use uuid::Uuid;

use crate::app::{build_router, AppState, StoreSet};
use crate::auth::passwords::hash_password;
use crate::infra::{
    MockApiKeyStore, MockChatStore, MockCredentialStore, MockFolderStore, MockMessageStore,
    MockModelStore, MockPinStore, MockSessionStore, MockUserStore, PgUserStore,
};
use crate::store::{users::UserUpdate, ConfigStore};
use crate::store::{CredentialStore, UserRecord, UserStore};

const SECRET: &str = "test-secret-key-for-jwt-encoding-at-least-256-bits-long!!";
const CONFIG_URI: &str = "/api/v1/auths/admin/config";

struct Harness {
    app: Router,
    users: Arc<MockUserStore>,
    credentials: Arc<MockCredentialStore>,
    signup_enabled: Arc<AtomicBool>,
    next_id: AsyncMutex<u128>,
}

impl Harness {
    /// Monotonic fixture ids so `get_first_user` (min id) is deterministic.
    async fn id(&self) -> Uuid {
        let mut n = self.next_id.lock().await;
        *n += 1;
        Uuid::from_u128(*n)
    }
}

fn harness() -> Harness {
    let users = Arc::new(MockUserStore::default());
    let credentials = Arc::new(MockCredentialStore::default());
    let signup_enabled = Arc::new(AtomicBool::new(true));
    let state = AppState {
        stores: Arc::new(StoreSet {
            users: users.clone(),
            credentials: credentials.clone(),
            sessions: Arc::new(MockSessionStore::default()),
            api_keys: Arc::new(MockApiKeyStore::default()),
            chats: Arc::new(MockChatStore::default()),
            folders: Arc::new(MockFolderStore::default()),
            messages: Arc::new(MockMessageStore::default()),
            models: Arc::new(MockModelStore::default()),
            pins: Arc::new(MockPinStore::default()),
            files: Arc::new(crate::infra::MockFileStore::default()),
            connections: Arc::new(crate::infra::MockConnectionStore::default()),
            configs: Arc::new(crate::infra::MockConfigStore::default()),
            groups: Arc::new(crate::infra::MockGroupStore::default()),
            access_grants: Arc::new(crate::infra::MockAccessGrantStore::default()),
            knowledge: Arc::new(crate::infra::MockKnowledgeStore::new(Arc::new(
                crate::infra::MockAccessGrantStore::default(),
            ))),
            knowledge_chunks: Arc::new(crate::infra::MockKnowledgeChunkStore::default()),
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
        jwt_secret: SECRET.into(),
        default_user_role: "pending".into(),
        signup_enabled: signup_enabled.clone(),
        openai_provider: None,
        ollama_provider: None,
    };
    let app = build_router(state);
    Harness {
        app,
        users,
        credentials,
        signup_enabled,
        next_id: AsyncMutex::new(100),
    }
}

/// Insert a user and sign in through the real auth handler.
async fn new_user(h: &Harness, role: &str) -> (Uuid, String) {
    let id = h.id().await;
    let email = format!("{id}@test.local");
    let user = UserRecord {
        id,
        email: email.clone(),
        name: format!("{role} user"),
        role: role.into(),
        profile_image_url: None,
    };
    h.users.insert(user).await;
    h.credentials
        .upsert_credential(id, &hash_password("testpass123").unwrap())
        .await
        .unwrap();
    let body = Some(json!({"email": email, "password": "testpass123"}));
    let (status, body) = call(&h.app, "POST", "/api/v1/auths/signin", None, body).await;
    assert_eq!(status, StatusCode::OK);
    (id, body["token"].as_str().unwrap().to_string())
}

async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        b = b.header("Authorization", format!("Bearer {token}"));
    }
    let req = match body {
        Some(v) => b
            .header("Content-Type", "application/json")
            .body(Body::from(v.to_string()))
            .unwrap(),
        None => b.body(Body::empty()).unwrap(),
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 64 * 1024)
        .await
        .unwrap();
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

#[tokio::test]
async fn contract_list_detail_and_role_update() {
    let h = harness();
    let (_admin_id, admin) = new_user(&h, "admin").await;
    let (target, _) = new_user(&h, "pending").await;
    let tok = Some(admin.as_str());
    let (st, list) = call(&h.app, "GET", "/api/v1/users/", tok, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list["total"], 2);
    let id = target.to_string();
    let users = list["users"].as_array().unwrap();
    let entry = users.iter().find(|u| u["id"] == id.as_str()).unwrap();
    for key in [
        "id",
        "email",
        "name",
        "role",
        "profile_image_url",
        "archived_at",
        "group_ids",
        "team_ids",
    ] {
        assert!(entry.get(key).is_some(), "missing {key}");
    }
    assert_eq!(entry["role"], "pending");
    assert!(entry["archived_at"].is_null());
    assert_eq!(entry["group_ids"], json!([]));
    let detail = format!("/api/v1/users/{id}");
    let (st, got) = call(&h.app, "GET", &detail, tok, None).await;
    assert_eq!((st, got["id"].clone()), (StatusCode::OK, json!(id)));
    let update_uri = format!("/api/v1/users/{id}/update");
    let body = Some(json!({"role": "user"}));
    let (st, updated) = call(&h.app, "POST", &update_uri, tok, body).await;
    let expected = (StatusCode::OK, json!("user"));
    assert_eq!((st, updated["role"].clone()), expected);
    let filtered_uri = "/api/v1/users/?role=user&order_by=email&direction=asc";
    let (st, filtered) = call(&h.app, "GET", filtered_uri, tok, None).await;
    assert_eq!((st, filtered["total"].clone()), (StatusCode::OK, json!(1)));
    assert_eq!(filtered["users"][0]["id"], id.as_str());
}

#[tokio::test]
async fn flow_archive_restore_delete() {
    let h = harness();
    let (_a, admin) = new_user(&h, "admin").await;
    let (target, target_token) = new_user(&h, "user").await;
    let tok = Some(admin.as_str());
    let uri = format!("/api/v1/users/{target}");
    let archive_uri = format!("{uri}/archive");
    let (st, archived) = call(&h.app, "POST", &archive_uri, tok, None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(archived["archived_at"].as_i64().unwrap() > 0);
    // Archive revokes the target's sessions via credential version bump.
    let member = Some(target_token.as_str());
    let (st, _) = call(&h.app, "GET", "/api/v1/users/", member, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (st, again) = call(&h.app, "POST", &archive_uri, tok, None).await;
    let (ok_again, ok_first) = (
        again["archived_at"].clone(),
        archived["archived_at"].clone(),
    );
    assert_eq!((st, ok_again), (StatusCode::OK, ok_first));
    let filter_uri = "/api/v1/users/?archived=true";
    let (st, listed) = call(&h.app, "GET", filter_uri, tok, None).await;
    assert_eq!((st, listed["total"].clone()), (StatusCode::OK, json!(1)));
    let (st, restored) = call(&h.app, "POST", &format!("{uri}/restore"), tok, None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(restored["archived_at"].is_null());
    let (st, deleted) = call(&h.app, "DELETE", &uri, tok, None).await;
    assert_eq!((st, deleted), (StatusCode::OK, json!(true)));
    let (st, _) = call(&h.app, "GET", &uri, tok, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = call(&h.app, "DELETE", &uri, tok, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn flow_admin_only_negatives() {
    let h = harness();
    let (_a, admin) = new_user(&h, "admin").await;
    let (member, member_token) = new_user(&h, "user").await;
    let (_p, pending_token) = new_user(&h, "pending").await;
    let id = member.to_string();
    let routes: Vec<(&str, String, Option<Value>)> = vec![
        ("GET", "/api/v1/users/".into(), None),
        ("GET", format!("/api/v1/users/{id}"), None),
        (
            "POST",
            format!("/api/v1/users/{id}/update"),
            Some(json!({"role": "admin"})),
        ),
        ("DELETE", format!("/api/v1/users/{id}"), None),
        ("POST", format!("/api/v1/users/{id}/archive"), None),
        ("POST", format!("/api/v1/users/{id}/restore"), None),
        ("GET", CONFIG_URI.into(), None),
        (
            "POST",
            CONFIG_URI.into(),
            Some(json!({"ENABLE_SIGNUP": true})),
        ),
    ];
    for token in [&member_token, &pending_token] {
        for (method, uri, body) in &routes {
            let (st, _) = call(&h.app, method, uri, Some(token), body.clone()).await;
            assert_eq!(st, StatusCode::FORBIDDEN, "{method} {uri}");
        }
    }
    for uri in ["/api/v1/users/", CONFIG_URI] {
        let (st, _) = call(&h.app, "GET", uri, None, None).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "{uri}");
    }
    let tok = Some(admin.as_str());
    let (st, _) = call(&h.app, "GET", "/api/v1/users/", tok, None).await;
    assert_eq!(st, StatusCode::OK);
}

#[tokio::test]
async fn flow_primary_admin_and_self_protections() {
    let h = harness();
    let (first, first_token) = new_user(&h, "admin").await;
    let (second, second_token) = new_user(&h, "admin").await;
    let f = format!("/api/v1/users/{first}");
    let s = format!("/api/v1/users/{second}");
    let (t1, t2) = (first_token.as_str(), second_token.as_str());
    let cases = [
        (
            "POST",
            format!("{f}/update"),
            t2,
            Some(json!({"role": "user"})),
        ),
        ("DELETE", f.clone(), t2, None),
        ("POST", format!("{f}/archive"), t2, None),
        (
            "POST",
            format!("{f}/update"),
            t1,
            Some(json!({"role": "pending"})),
        ),
        ("DELETE", f, t1, None),
        ("DELETE", s.clone(), t2, None),
        ("POST", format!("{s}/archive"), t2, None),
    ];
    for (method, uri, token, body) in cases {
        let (st, _) = call(&h.app, method, &uri, Some(token), body).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{method} {uri}");
    }
}

#[tokio::test]
async fn flow_update_validation_and_admin_config() {
    let h = harness();
    let (admin, token) = new_user(&h, "admin").await;
    let (target, _) = new_user(&h, "pending").await;
    let tok = Some(token.as_str());
    let uri = format!("/api/v1/users/{target}/update");
    let bad = [
        json!({"role": "root"}),
        json!({"email": "not-an-email"}),
        json!({"email": format!("{admin}@test.local")}),
        json!({"password": "short"}),
    ];
    for body in bad {
        let (st, _) = call(&h.app, "POST", &uri, tok, Some(body)).await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
    }
    let new_email = " Mixed@Test.Local ";
    let body = json!({"email": new_email, "name": "Renamed", "password": "longenough1"});
    let (st, updated) = call(&h.app, "POST", &uri, tok, Some(body)).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(updated["email"], "mixed@test.local");
    assert_eq!(updated["name"], "Renamed");

    let (st, cfg) = call(&h.app, "GET", CONFIG_URI, tok, None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cfg["ENABLE_SIGNUP"], true);
    assert_eq!(cfg["DEFAULT_USER_ROLE"], "pending");
    assert!(cfg.get("sessions_revoked").is_none());
    let body = json!({"ENABLE_SIGNUP": false, "DEFAULT_USER_ROLE": "user", "UNKNOWN": 1});
    let (st, cfg) = call(&h.app, "POST", CONFIG_URI, tok, Some(body)).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(cfg["ENABLE_SIGNUP"], false);
    assert_eq!(cfg["DEFAULT_USER_ROLE"], "user");
    assert_eq!(cfg["sessions_revoked"], false);
    assert!(!h.signup_enabled.load(Ordering::SeqCst));
    let (_, cfg) = call(&h.app, "GET", CONFIG_URI, tok, None).await;
    assert_eq!(cfg["ENABLE_SIGNUP"], false);
    let bad_cfgs = [
        json!({"DEFAULT_USER_ROLE": "root"}),
        json!({"ENABLE_SIGNUP": "yes"}),
    ];
    for body in bad_cfgs {
        let (st, _) = call(&h.app, "POST", CONFIG_URI, tok, Some(body)).await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
    }
    let (st, _) = call(&h.app, "GET", "/api/v1/users/search", tok, None).await;
    assert_eq!(st, StatusCode::NOT_IMPLEMENTED);
}

#[tokio::test]
async fn pg_user_admin_store_roundtrip() {
    let url = crate::require_db!();
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    let store = PgUserStore::new(pool.clone());
    let (a, b) = (Uuid::now_v7(), Uuid::now_v7());
    for (id, role) in [(a, "pending"), (b, "user")] {
        let rec = UserRecord {
            id,
            email: format!("{id}@test.local"),
            name: "PG Admin".into(),
            role: role.into(),
            profile_image_url: None,
        };
        store.create_user(rec).await.unwrap();
    }
    let listed = store.list_admin_users().await.unwrap();
    assert!(listed.iter().any(|u| u.id == a && u.archived_at.is_none()));
    assert!(store.get_first_user().await.unwrap().is_some());
    let update = UserUpdate {
        role: Some("admin".into()),
        name: Some("Renamed".into()),
        ..Default::default()
    };
    let updated = store.update_user(a, update).await.unwrap().unwrap();
    assert_eq!(updated.role, "admin");
    assert_eq!(updated.name, "Renamed");
    let archive = UserUpdate {
        archived: Some(true),
        ..Default::default()
    };
    let archived = store.update_user(a, archive).await.unwrap().unwrap();
    assert!(archived.archived_at.is_some());
    let restore = UserUpdate {
        archived: Some(false),
        ..Default::default()
    };
    let restored = store.update_user(a, restore).await.unwrap().unwrap();
    assert!(restored.archived_at.is_none());
    let key = format!("test.users.{}", Uuid::now_v7());
    let configs = crate::infra::PgConfigStore::new(pool.clone());
    assert!(configs.get(&key).await.unwrap().is_none());
    configs
        .upsert(vec![(key.clone(), json!({"on": true}))])
        .await
        .unwrap();
    let stored = configs.get(&key).await.unwrap().unwrap().value;
    assert_eq!(stored, json!({"on": true}));
    assert!(store.delete_user(a).await.unwrap());
    assert!(store.get_admin_user(a).await.unwrap().is_none());
    let del_cfg = sqlx::query("DELETE FROM config WHERE key = $1");
    let del_cfg = del_cfg.bind(&key).execute(&pool).await.unwrap();
    assert_eq!(del_cfg.rows_affected(), 1);
    let del_user = sqlx::query("DELETE FROM users WHERE id = $1");
    let del_user = del_user.bind(b).execute(&pool).await.unwrap();
    assert_eq!(del_user.rows_affected(), 1);
}
