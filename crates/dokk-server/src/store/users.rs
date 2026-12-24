#![allow(missing_docs)]

use async_trait::async_trait;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRecord {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub role: String,
    pub profile_image_url: Option<String>,
}

#[async_trait]
pub trait UserStore: Send + Sync {
    async fn get_user(&self, id: Uuid) -> Result<Option<UserRecord>, crate::error::ServerError>;
    async fn get_user_by_email(
        &self,
        email: &str,
    ) -> Result<Option<UserRecord>, crate::error::ServerError>;
    async fn create_user(
        &self,
        record: UserRecord,
    ) -> Result<UserRecord, crate::error::ServerError>;
    async fn count_users(&self) -> Result<i64, crate::error::ServerError>;
    async fn update_user_role(&self, id: Uuid, role: &str)
        -> Result<(), crate::error::ServerError>;
    async fn list_users(&self) -> Result<Vec<UserRecord>, crate::error::ServerError>;
}
