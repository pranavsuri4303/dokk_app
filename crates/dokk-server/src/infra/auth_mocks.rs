//! In-memory mock stores for credentials, sessions, and API keys.
//! Row types live in [`super::auth_rows`].

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::collections::HashMap;
use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{
    ApiKeyRecord, ApiKeyStore, CredentialRecord, CredentialStore, SessionRecord, SessionStore,
};

// Mock stores

/// In-memory mock [`CredentialStore`].
#[derive(Default)]
pub struct MockCredentialStore {
    credentials: AsyncMutex<HashMap<Uuid, CredentialRecord>>,
}

impl MockCredentialStore {
    /// Insert a credential (for test setup).
    pub async fn insert(&self, record: CredentialRecord) {
        self.credentials.lock().await.insert(record.user_id, record);
    }
}

#[async_trait]
impl CredentialStore for MockCredentialStore {
    async fn get_credential(&self, user_id: Uuid) -> Result<Option<CredentialRecord>, ServerError> {
        Ok(self.credentials.lock().await.get(&user_id).cloned())
    }

    async fn upsert_credential(
        &self,
        user_id: Uuid,
        password_hash: &str,
    ) -> Result<i32, ServerError> {
        let mut map = self.credentials.lock().await;
        let version = map.get(&user_id).map_or(0, |c| c.version) + 1;
        map.insert(
            user_id,
            CredentialRecord {
                user_id,
                password_hash: password_hash.to_string(),
                version,
            },
        );
        Ok(version)
    }

    async fn bump_version(&self, user_id: Uuid) -> Result<i32, ServerError> {
        let mut map = self.credentials.lock().await;
        if let Some(rec) = map.get_mut(&user_id) {
            rec.version += 1;
            Ok(rec.version)
        } else {
            Ok(0)
        }
    }

    async fn get_version(&self, user_id: Uuid) -> Result<i32, ServerError> {
        Ok(self
            .credentials
            .lock()
            .await
            .get(&user_id)
            .map_or(0, |c| c.version))
    }
}

/// In-memory mock [`SessionStore`].
#[derive(Default)]
pub struct MockSessionStore {
    sessions: AsyncMutex<HashMap<Uuid, SessionRecord>>,
}

impl MockSessionStore {
    /// Insert a session (for test setup).
    pub async fn insert(&self, record: SessionRecord) {
        self.sessions.lock().await.insert(record.id, record);
    }
}

#[async_trait]
impl SessionStore for MockSessionStore {
    async fn create_session(&self, record: SessionRecord) -> Result<SessionRecord, ServerError> {
        self.sessions.lock().await.insert(record.id, record.clone());
        Ok(record)
    }

    async fn get_session(&self, id: Uuid) -> Result<Option<SessionRecord>, ServerError> {
        Ok(self.sessions.lock().await.get(&id).cloned())
    }

    async fn set_pkce_challenge(
        &self,
        id: Uuid,
        code_challenge: &str,
        redirect_uri: &str,
    ) -> Result<(), ServerError> {
        let mut map = self.sessions.lock().await;
        if let Some(rec) = map.get_mut(&id) {
            if let serde_json::Value::Object(ref mut obj) = rec.data {
                obj.insert("code_challenge".into(), code_challenge.into());
                obj.insert("redirect_uri".into(), redirect_uri.into());
            }
        }
        Ok(())
    }

    async fn set_code_hash(&self, id: Uuid, code_hash: &str) -> Result<(), ServerError> {
        let mut map = self.sessions.lock().await;
        if let Some(rec) = map.get_mut(&id) {
            if let serde_json::Value::Object(ref mut obj) = rec.data {
                obj.insert("code_hash".into(), code_hash.into());
            }
        }
        Ok(())
    }

    async fn set_user_id(
        &self,
        id: Uuid,
        user_id: Uuid,
        credential_version: i32,
    ) -> Result<(), ServerError> {
        let mut map = self.sessions.lock().await;
        if let Some(rec) = map.get_mut(&id) {
            rec.user_id = Some(user_id);
            if let serde_json::Value::Object(ref mut obj) = rec.data {
                obj.insert("credential_version".into(), credential_version.into());
            }
        }
        Ok(())
    }

    async fn consume_code(
        &self,
        id: Uuid,
        code_hash: &str,
    ) -> Result<Option<SessionRecord>, ServerError> {
        let mut map = self.sessions.lock().await;
        if let Some(rec) = map.get_mut(&id) {
            if rec.data.get("code_hash").and_then(|v| v.as_str()) == Some(code_hash) {
                if let serde_json::Value::Object(ref mut obj) = rec.data {
                    // Match the Pg adapter: clear only code_hash; the
                    // challenge stays for the exchange verifier check.
                    obj.remove("code_hash");
                }
                return Ok(Some(rec.clone()));
            }
        }
        Ok(None)
    }

    async fn activate_session(
        &self,
        id: Uuid,
        user_id: Uuid,
        token_hash: &str,
        refresh_token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<(), ServerError> {
        let mut map = self.sessions.lock().await;
        if let Some(rec) = map.get_mut(&id) {
            rec.user_id = Some(user_id);
            rec.token_hash = Some(token_hash.to_string());
            rec.refresh_token_hash = Some(refresh_token_hash.to_string());
            rec.expires_at = expires_at;
        }
        Ok(())
    }

    async fn rotate_tokens(
        &self,
        id: Uuid,
        old_refresh_hash: &str,
        new_token_hash: &str,
        new_refresh_hash: &str,
        expires_at: DateTime<Utc>,
        _request_hash: Option<&str>,
    ) -> Result<Option<SessionRecord>, ServerError> {
        let mut map = self.sessions.lock().await;
        if let Some(rec) = map.get_mut(&id) {
            if rec.refresh_token_hash.as_deref() == Some(old_refresh_hash) {
                rec.token_hash = Some(new_token_hash.to_string());
                rec.refresh_token_hash = Some(new_refresh_hash.to_string());
                rec.expires_at = expires_at;
                return Ok(Some(rec.clone()));
            }
        }
        Ok(None)
    }

    async fn revoke_session(&self, id: Uuid) -> Result<(), ServerError> {
        self.sessions.lock().await.remove(&id);
        Ok(())
    }

    async fn get_session_by_token_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<SessionRecord>, ServerError> {
        Ok(self
            .sessions
            .lock()
            .await
            .values()
            .find(|s| s.token_hash.as_deref() == Some(token_hash))
            .cloned())
    }
}

/// In-memory mock [`ApiKeyStore`].
#[derive(Default)]
pub struct MockApiKeyStore {
    keys: AsyncMutex<HashMap<Uuid, ApiKeyRecord>>,
}

impl MockApiKeyStore {
    /// Insert a key (for test setup).
    pub async fn insert(&self, record: ApiKeyRecord) {
        self.keys.lock().await.insert(record.id, record);
    }
}

#[async_trait]
impl ApiKeyStore for MockApiKeyStore {
    async fn create_key(&self, record: ApiKeyRecord) -> Result<ApiKeyRecord, ServerError> {
        self.keys.lock().await.insert(record.id, record.clone());
        Ok(record)
    }

    async fn get_key_by_hash(&self, key_hash: &str) -> Result<Option<ApiKeyRecord>, ServerError> {
        Ok(self
            .keys
            .lock()
            .await
            .values()
            .find(|k| {
                k.key_hash == key_hash
                    && k.revoked_at.is_none()
                    && k.expires_at.is_none_or(|e| e > Utc::now())
            })
            .cloned())
    }

    async fn list_keys(&self, user_id: Uuid) -> Result<Vec<ApiKeyRecord>, ServerError> {
        Ok(self
            .keys
            .lock()
            .await
            .values()
            .filter(|k| k.user_id == user_id && k.revoked_at.is_none())
            .cloned()
            .collect())
    }

    async fn revoke_key(&self, id: Uuid) -> Result<(), ServerError> {
        if let Some(rec) = self.keys.lock().await.get_mut(&id) {
            rec.revoked_at = Some(Utc::now());
        }
        Ok(())
    }

    async fn touch_key(&self, id: Uuid) -> Result<(), ServerError> {
        if let Some(rec) = self.keys.lock().await.get_mut(&id) {
            rec.last_used_at = Some(Utc::now());
        }
        Ok(())
    }
}
