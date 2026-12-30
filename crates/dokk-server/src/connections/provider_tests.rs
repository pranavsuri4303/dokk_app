//! Tests for per-user provider resolution (`resolve_for_user`).
#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]

use super::crypto;
use super::provider::resolve_for_user;
use crate::app::{AppState, StoreSet};
use crate::auth::flow_tests::TEST_SECRET;
use crate::completions::providers::{DemoProvider, Provider};
use crate::error::ServerError;
use crate::infra::{
    MockAccessGrantStore, MockApiKeyStore, MockApprovalStore, MockAuxModelStore, MockChatStore,
    MockCompactionStore, MockConfigStore, MockConnectionStore, MockCredentialStore,
    MockEventLogStore, MockFileStore, MockFolderStore, MockGroupStore, MockKnowledgeChunkStore,
    MockKnowledgeStore, MockMcpServerStore, MockMessageStore, MockModelStore, MockPinStore,
    MockPromptStore, MockRealtimeHandle, MockSessionSearchStore, MockSessionStore,
    MockToolServerStore, MockUserStore, MockWorkspaceStore,
};
use crate::store::{ConnectionRecord, ModelRecord};
use chrono::Utc;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Once};
use uuid::Uuid;

const TEST_ENC_KEY: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=";
static ENC_ONCE: Once = Once::new();

fn ensure_encryption_key() {
    ENC_ONCE.call_once(|| {
        std::env::set_var("DOKK_ENCRYPTION_KEY", TEST_ENC_KEY);
    });
}

fn model(id: &str, bmid: Option<&str>, meta: Option<serde_json::Value>) -> ModelRecord {
    let now = Utc::now();
    ModelRecord {
        id: id.into(),
        user_id: None,
        base_model_id: bmid.map(String::from),
        name: id.into(),
        meta,
        params: None,
        is_active: true,
        created_at: now,
        updated_at: now,
    }
}

fn connection(
    uid: Uuid,
    kind: &str,
    url: &str,
    config: Option<serde_json::Value>,
) -> ConnectionRecord {
    let now = Utc::now();
    ConnectionRecord {
        id: Uuid::now_v7(),
        user_id: uid,
        kind: kind.into(),
        url: url.into(),
        key_hash: None,
        key_ciphertext: None,
        key_hint: None,
        config,
        created_at: now,
        updated_at: now,
    }
}

fn openai_with_key(uid: Uuid, url: &str, config: Option<serde_json::Value>) -> ConnectionRecord {
    let mut c = connection(uid, "openai", url, config);
    let key = crate::config::parse_encryption_key(Some(TEST_ENC_KEY))
        .unwrap()
        .unwrap();
    let ct = crypto::encrypt(&key, &crypto::connection_aad(c.id), b"sk-test").unwrap();
    c.key_ciphertext = Some(ct);
    c
}

fn test_state(
    connections: Arc<MockConnectionStore>,
    openai: Option<Arc<dyn Provider>>,
    ollama: Option<Arc<dyn Provider>>,
) -> AppState {
    AppState {
        stores: Arc::new(StoreSet {
            users: Arc::new(MockUserStore::default()),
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
            files: Arc::new(MockFileStore::default()),
            connections,
            configs: Arc::new(MockConfigStore::default()),
            groups: Arc::new(MockGroupStore::default()),
            access_grants: Arc::new(MockAccessGrantStore::default()),
            knowledge: Arc::new(MockKnowledgeStore::new(Arc::new(
                MockAccessGrantStore::default(),
            ))),
            knowledge_chunks: Arc::new(MockKnowledgeChunkStore::default()),
            realtime: Arc::new(MockRealtimeHandle::default()),
            session_events: Arc::new(MockEventLogStore::default()),
            approvals: Arc::new(MockApprovalStore::default()),
            mcp: Arc::new(MockMcpServerStore::default()),
            workspaces: Arc::new(MockWorkspaceStore::default()),
            search: Arc::new(MockSessionSearchStore::default()),
            compactions: Arc::new(MockCompactionStore::default()),
            aux_models: Arc::new(MockAuxModelStore::default()),
        }),
        jwt_secret: TEST_SECRET.into(),
        default_user_role: "pending".into(),
        signup_enabled: Arc::new(AtomicBool::new(true)),
        openai_provider: openai,
        ollama_provider: ollama,
    }
}

fn demo() -> Arc<dyn Provider> {
    Arc::new(DemoProvider::new())
}

#[tokio::test]
async fn demo_prefix_uses_demo_provider() {
    let state = test_state(Arc::new(MockConnectionStore::default()), None, None);
    let m = model("demo-assistant", Some("demo:assistant"), None);
    let r = resolve_for_user(&state, Uuid::now_v7(), &m).await.unwrap();
    assert_eq!(r.provider.id(), "demo");
    assert_eq!(r.model, "demo-assistant");
}

#[tokio::test]
async fn acp_prefix_errors() {
    let state = test_state(Arc::new(MockConnectionStore::default()), None, None);
    let m = model("acp-x", Some("acp:claude"), None);
    assert!(resolve_for_user(&state, Uuid::now_v7(), &m).await.is_err());
}

#[tokio::test]
async fn ollama_prefix_uses_connection_url() {
    let connections = Arc::new(MockConnectionStore::default());
    let uid = Uuid::now_v7();
    connections.insert(connection(uid, "ollama", "http://gpu:11434", None));
    let state = test_state(connections, None, None);
    let m = model("my-llama", Some("ollama:llama3"), None);
    let r = resolve_for_user(&state, uid, &m).await.unwrap();
    assert_eq!(r.provider.id(), "ollama");
    assert_eq!(r.model, "llama3");
}

#[tokio::test]
async fn ollama_falls_back_to_global() {
    let state = test_state(Arc::new(MockConnectionStore::default()), None, Some(demo()));
    let m = model("my-llama", Some("ollama:llama3"), None);
    let r = resolve_for_user(&state, Uuid::now_v7(), &m).await.unwrap();
    assert_eq!(r.provider.id(), "demo");
    assert_eq!(r.model, "llama3");
}

#[tokio::test]
async fn openai_connection_id_from_meta() {
    ensure_encryption_key();
    let connections = Arc::new(MockConnectionStore::default());
    let uid = Uuid::now_v7();
    let conn = openai_with_key(uid, "https://api.openai.com/v1", None);
    let cid = conn.id;
    connections.insert(conn);
    let state = test_state(connections, None, None);
    let m = model(
        "gpt",
        None,
        Some(serde_json::json!({"connection_id": cid.to_string()})),
    );
    let r = resolve_for_user(&state, uid, &m).await.unwrap();
    assert_eq!(r.provider.id(), "openai");
    assert_eq!(r.model, "gpt");
}

#[tokio::test]
async fn openai_prefix_matches_config() {
    ensure_encryption_key();
    let connections = Arc::new(MockConnectionStore::default());
    let uid = Uuid::now_v7();
    connections.insert(openai_with_key(
        uid,
        "https://aliyun.example/v1",
        Some(serde_json::json!({"prefix": "aliyun"})),
    ));
    let state = test_state(connections, None, None);
    let m = model("qwen", Some("aliyun:qwen-max"), None);
    let r = resolve_for_user(&state, uid, &m).await.unwrap();
    assert_eq!(r.provider.id(), "openai");
    assert_eq!(r.model, "qwen-max");
}

#[tokio::test]
async fn openai_single_connection_is_selected() {
    ensure_encryption_key();
    let connections = Arc::new(MockConnectionStore::default());
    let uid = Uuid::now_v7();
    connections.insert(openai_with_key(uid, "https://api.openai.com/v1", None));
    let state = test_state(connections, None, None);
    let m = model("my-gpt", Some("gpt-4"), None);
    let r = resolve_for_user(&state, uid, &m).await.unwrap();
    assert_eq!(r.provider.id(), "openai");
    assert_eq!(r.model, "my-gpt");
}

#[tokio::test]
async fn openai_connection_without_key_is_selected() {
    let connections = Arc::new(MockConnectionStore::default());
    let uid = Uuid::now_v7();
    connections.insert(connection(uid, "openai", "http://localhost:1234/v1", None));
    let state = test_state(connections, None, None);
    let m = model("local-llama", Some("local-llama"), None);
    let r = resolve_for_user(&state, uid, &m).await.unwrap();
    assert_eq!(r.provider.id(), "openai");
    assert_eq!(r.model, "local-llama");
}

#[tokio::test]
async fn openai_falls_back_to_global() {
    let state = test_state(Arc::new(MockConnectionStore::default()), Some(demo()), None);
    let m = model("my-gpt", Some("gpt-4"), None);
    let r = resolve_for_user(&state, Uuid::now_v7(), &m).await.unwrap();
    assert_eq!(r.provider.id(), "demo");
    assert_eq!(r.model, "my-gpt");
}

#[tokio::test]
async fn openai_multiple_connections_is_ambiguous() {
    ensure_encryption_key();
    let connections = Arc::new(MockConnectionStore::default());
    let uid = Uuid::now_v7();
    connections.insert(openai_with_key(uid, "https://a.example/v1", None));
    connections.insert(openai_with_key(uid, "https://b.example/v1", None));
    let state = test_state(connections, None, None);
    let m = model("gpt", None, None);
    assert!(matches!(
        resolve_for_user(&state, uid, &m).await,
        Err(ServerError::InvalidRequest(_))
    ));
}
