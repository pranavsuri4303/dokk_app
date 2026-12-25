//! In-memory mock store for `UserStore`. Chat and message mocks live in
//! [`super::chats_mocks`]; auth mocks live in [`super::auth_mocks`].
#![allow(missing_docs, clippy::doc_markdown)]

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::collections::HashMap;
use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::users::{AdminUserRecord, UserUpdate};
use crate::store::{UserRecord, UserStore};

#[derive(Default)]
pub struct MockUserStore {
    users: AsyncMutex<HashMap<Uuid, UserRecord>>,
    archived: AsyncMutex<HashMap<Uuid, DateTime<Utc>>>,
    config: AsyncMutex<HashMap<String, Value>>,
}

impl MockUserStore {
    pub async fn insert(&self, user: UserRecord) {
        self.users.lock().await.insert(user.id, user);
    }

    async fn admin_row(&self, user: &UserRecord) -> AdminUserRecord {
        let archived_at = self.archived.lock().await.get(&user.id).copied();
        AdminUserRecord {
            id: user.id,
            email: user.email.clone(),
            name: user.name.clone(),
            role: user.role.clone(),
            profile_image_url: user.profile_image_url.clone(),
            archived_at,
        }
    }
}

#[async_trait]
impl UserStore for MockUserStore {
    async fn get_user(&self, id: Uuid) -> Result<Option<UserRecord>, ServerError> {
        Ok(self.users.lock().await.get(&id).cloned())
    }

    async fn get_user_by_email(&self, email: &str) -> Result<Option<UserRecord>, ServerError> {
        Ok(self
            .users
            .lock()
            .await
            .values()
            .find(|u| u.email == email)
            .cloned())
    }

    async fn create_user(&self, record: UserRecord) -> Result<UserRecord, ServerError> {
        let mut map = self.users.lock().await;
        if map.values().any(|u| u.email == record.email) {
            return Err(ServerError::Conflict("email already registered".into()));
        }
        map.insert(record.id, record.clone());
        Ok(record)
    }

    #[allow(clippy::cast_possible_wrap)]
    async fn count_users(&self) -> Result<i64, ServerError> {
        Ok(self.users.lock().await.len() as i64)
    }

    async fn update_user_role(&self, id: Uuid, role: &str) -> Result<(), ServerError> {
        if let Some(rec) = self.users.lock().await.get_mut(&id) {
            rec.role = role.to_string();
        }
        Ok(())
    }

    async fn list_users(&self) -> Result<Vec<UserRecord>, ServerError> {
        Ok(self.users.lock().await.values().cloned().collect())
    }

    async fn get_first_user(&self) -> Result<Option<AdminUserRecord>, ServerError> {
        let first = self
            .users
            .lock()
            .await
            .values()
            .min_by_key(|u| u.id)
            .cloned();
        match first {
            Some(user) => Ok(Some(self.admin_row(&user).await)),
            None => Ok(None),
        }
    }

    async fn get_admin_user(&self, id: Uuid) -> Result<Option<AdminUserRecord>, ServerError> {
        let user = self.users.lock().await.get(&id).cloned();
        match user {
            Some(user) => Ok(Some(self.admin_row(&user).await)),
            None => Ok(None),
        }
    }

    async fn list_admin_users(&self) -> Result<Vec<AdminUserRecord>, ServerError> {
        let users: Vec<UserRecord> = self.users.lock().await.values().cloned().collect();
        let archived = self.archived.lock().await.clone();
        Ok(users
            .into_iter()
            .map(|u| AdminUserRecord {
                archived_at: archived.get(&u.id).copied(),
                id: u.id,
                email: u.email,
                name: u.name,
                role: u.role,
                profile_image_url: u.profile_image_url,
            })
            .collect())
    }

    async fn update_user(
        &self,
        id: Uuid,
        update: UserUpdate,
    ) -> Result<Option<AdminUserRecord>, ServerError> {
        let mut users = self.users.lock().await;
        let Some(rec) = users.get_mut(&id) else {
            return Ok(None);
        };
        if let Some(role) = update.role {
            rec.role = role;
        }
        if let Some(name) = update.name {
            rec.name = name;
        }
        if let Some(email) = update.email {
            rec.email = email;
        }
        if let Some(url) = update.profile_image_url {
            rec.profile_image_url = Some(url);
        }
        let user = rec.clone();
        drop(users);
        if let Some(archived) = update.archived {
            let mut map = self.archived.lock().await;
            if archived {
                map.insert(id, Utc::now());
            } else {
                map.remove(&id);
            }
        }
        Ok(Some(self.admin_row(&user).await))
    }

    async fn delete_user(&self, id: Uuid) -> Result<bool, ServerError> {
        self.archived.lock().await.remove(&id);
        Ok(self.users.lock().await.remove(&id).is_some())
    }

    async fn get_config(&self, key: &str) -> Result<Option<Value>, ServerError> {
        Ok(self.config.lock().await.get(key).cloned())
    }

    async fn set_config(&self, key: &str, value: &Value) -> Result<(), ServerError> {
        self.config
            .lock()
            .await
            .insert(key.to_string(), value.clone());
        Ok(())
    }
}
