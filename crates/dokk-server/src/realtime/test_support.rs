//! Shared fixtures for the realtime test modules.

use std::sync::Arc;

use chrono::{Duration as ChronoDuration, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::auth::sessions_types::sha256_hex;
use crate::auth::tokens;
use crate::infra::{MockChatStore, MockCredentialStore, MockSessionStore, MockUserStore};
use crate::realtime::context::RealtimeContext;
use crate::store::{ChatRecord, SessionRecord, UserRecord};

pub(crate) const TEST_SECRET: &str = "test-secret-key-for-jwt-encoding-at-least-256-bits-long!!";

pub(crate) struct TestRealtime {
    pub ctx: RealtimeContext,
    pub users: Arc<MockUserStore>,
    pub credentials: Arc<MockCredentialStore>,
    pub sessions: Arc<MockSessionStore>,
    pub chats: Arc<MockChatStore>,
}

impl TestRealtime {
    pub fn new() -> Self {
        let users = Arc::new(MockUserStore::default());
        let credentials = Arc::new(MockCredentialStore::default());
        let sessions = Arc::new(MockSessionStore::default());
        let chats = Arc::new(MockChatStore::default());
        let ctx = RealtimeContext {
            users: users.clone(),
            credentials: credentials.clone(),
            sessions: sessions.clone(),
            chats: chats.clone(),
            jwt_secret: TEST_SECRET.into(),
        };
        Self {
            ctx,
            users,
            credentials,
            sessions,
            chats,
        }
    }

    /// Insert a user + active session; returns `(user_id, session_id, access_token)`.
    pub async fn add_session(&self, name: &str) -> (Uuid, Uuid, String) {
        let user_id = Uuid::now_v7();
        self.users
            .insert(UserRecord {
                id: user_id,
                email: format!("{user_id}@test.local"),
                name: name.to_string(),
                role: "user".into(),
                profile_image_url: None,
            })
            .await;
        let session_id = Uuid::now_v7();
        let token = tokens::create_access_token(session_id, TEST_SECRET).expect("access token");
        let now = Utc::now();
        self.sessions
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
        (user_id, session_id, token)
    }

    /// Insert a chat owned by `user_id`.
    pub async fn add_chat(&self, user_id: Uuid) -> Uuid {
        let chat_id = Uuid::now_v7();
        let now = Utc::now();
        self.chats
            .insert_chat(ChatRecord {
                id: chat_id,
                user_id,
                title: Some("Test chat".into()),
                chat: json!({}),
                current_message_id: None,
                folder_id: None,
                share_id: None,
                archived_at: None,
                meta: None,
                created_at: now,
                updated_at: now,
            })
            .await;
        chat_id
    }

    /// Add another active session (fresh access token) for an existing user.
    pub async fn add_token(&self, user_id: Uuid) -> String {
        let session_id = Uuid::now_v7();
        let token = tokens::create_access_token(session_id, TEST_SECRET).expect("access token");
        let now = Utc::now();
        self.sessions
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
        token
    }
}
