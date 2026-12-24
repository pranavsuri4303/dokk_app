//! In-memory mock store for `UserStore`. Chat and message mocks live in
//! [`super::chats_mocks`]; auth mocks live in [`super::auth_mocks`].
#![allow(missing_docs, clippy::doc_markdown)]

use async_trait::async_trait;
use std::collections::HashMap;
use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{UserRecord, UserStore};

#[derive(Default)]
pub struct MockUserStore {
    users: AsyncMutex<HashMap<Uuid, UserRecord>>,
}

impl MockUserStore {
    pub async fn insert(&self, user: UserRecord) {
        self.users.lock().await.insert(user.id, user);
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
}
