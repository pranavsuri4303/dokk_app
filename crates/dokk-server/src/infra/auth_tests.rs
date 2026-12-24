#[cfg(test)]
mod tests {
    use crate::infra::{MockApiKeyStore, MockCredentialStore, MockSessionStore};
    use crate::store::{ApiKeyRecord, ApiKeyStore, CredentialStore, SessionRecord, SessionStore};
    use chrono::Utc;
    use uuid::Uuid;

    #[tokio::test]
    async fn mock_credential_upsert_and_get() {
        let store = MockCredentialStore::default();
        let uid = Uuid::now_v7();
        let v = store.upsert_credential(uid, "hash1").await.unwrap();
        assert_eq!(v, 1);
        let rec = store.get_credential(uid).await.unwrap().unwrap();
        assert_eq!(rec.password_hash, "hash1");
        assert_eq!(rec.version, 1);
    }

    #[tokio::test]
    async fn mock_credential_upsert_bumps_version() {
        let store = MockCredentialStore::default();
        let uid = Uuid::now_v7();
        store.upsert_credential(uid, "hash1").await.unwrap();
        let v = store.upsert_credential(uid, "hash2").await.unwrap();
        assert_eq!(v, 2);
    }

    #[tokio::test]
    async fn mock_session_create_and_get() {
        let store = MockSessionStore::default();
        let sid = Uuid::now_v7();
        let record = SessionRecord {
            id: sid,
            user_id: None,
            token_hash: None,
            refresh_token_hash: None,
            data: serde_json::json!({"name": "Test"}),
            expires_at: Utc::now() + chrono::Duration::seconds(600),
            idle_timeout_sec: None,
            created_at: Utc::now(),
        };
        store.create_session(record).await.unwrap();
        let found = store.get_session(sid).await.unwrap().unwrap();
        assert_eq!(found.data["name"], "Test");
    }

    #[tokio::test]
    async fn mock_consume_code_single_use() {
        let store = MockSessionStore::default();
        let sid = Uuid::now_v7();
        let record = SessionRecord {
            id: sid,
            user_id: None,
            token_hash: None,
            refresh_token_hash: None,
            data: serde_json::json!({"code_hash": "abc123"}),
            expires_at: Utc::now() + chrono::Duration::seconds(600),
            idle_timeout_sec: None,
            created_at: Utc::now(),
        };
        store.create_session(record).await.unwrap();
        let consumed = store.consume_code(sid, "abc123").await.unwrap();
        assert!(consumed.is_some());
        let consumed2 = store.consume_code(sid, "abc123").await.unwrap();
        assert!(consumed2.is_none());
    }

    #[tokio::test]
    async fn mock_api_key_create_and_revoke() {
        let store = MockApiKeyStore::default();
        let kid = Uuid::now_v7();
        let uid = Uuid::now_v7();
        let record = ApiKeyRecord {
            id: kid,
            user_id: uid,
            key_hash: "hash123".into(),
            hint: Some("sk-...abc".into()),
            name: Some("my-key".into()),
            expires_at: None,
            last_used_at: None,
            revoked_at: None,
            created_at: Utc::now(),
        };
        store.create_key(record).await.unwrap();
        let found = store.get_key_by_hash("hash123").await.unwrap().unwrap();
        assert_eq!(found.name.as_deref(), Some("my-key"));
        store.revoke_key(kid).await.unwrap();
        let after = store.get_key_by_hash("hash123").await.unwrap();
        assert!(after.is_none());
    }

    #[tokio::test]
    async fn mock_code_hash_flow_single_use() {
        let store = MockSessionStore::default();
        let sid = Uuid::now_v7();
        let record = SessionRecord {
            id: sid,
            user_id: None,
            token_hash: None,
            refresh_token_hash: None,
            data: serde_json::json!({"name": "Test"}),
            expires_at: Utc::now() + chrono::Duration::seconds(600),
            idle_timeout_sec: None,
            created_at: Utc::now(),
        };
        store.create_session(record).await.unwrap();
        store
            .set_pkce_challenge(sid, &"c".repeat(43), "http://127.0.0.1:9000/cb")
            .await
            .unwrap();
        // The request step must NOT set code_hash (vendor sessions.py:122-130).
        assert!(store
            .consume_code(sid, "digest-of-code")
            .await
            .unwrap()
            .is_none());
        // Authorize persists digest(code) (vendor :297); exchange consumes once.
        store.set_code_hash(sid, "digest-of-code").await.unwrap();
        assert!(store
            .consume_code(sid, "digest-of-code")
            .await
            .unwrap()
            .is_some());
        assert!(store
            .consume_code(sid, "digest-of-code")
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn mock_expired_api_key_rejected() {
        let store = MockApiKeyStore::default();
        let record = ApiKeyRecord {
            id: Uuid::now_v7(),
            user_id: Uuid::now_v7(),
            key_hash: "expired-hash".into(),
            hint: None,
            name: Some("expired".into()),
            expires_at: Some(Utc::now() - chrono::Duration::seconds(60)),
            last_used_at: None,
            revoked_at: None,
            created_at: Utc::now(),
        };
        store.create_key(record).await.unwrap();
        assert!(store
            .get_key_by_hash("expired-hash")
            .await
            .unwrap()
            .is_none());
    }
}
