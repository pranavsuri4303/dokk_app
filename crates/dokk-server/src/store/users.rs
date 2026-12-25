#![allow(missing_docs)]

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRecord {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub role: String,
    pub profile_image_url: Option<String>,
}

/// Admin-facing user row: profile plus archive state (`users.archived_at`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminUserRecord {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub role: String,
    pub profile_image_url: Option<String>,
    pub archived_at: Option<DateTime<Utc>>,
}

/// Partial admin update; `None` leaves a field unchanged. `archived = Some(true)`
/// stamps `archived_at`, `Some(false)` clears it (vendor `set_archived`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserUpdate {
    pub role: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub profile_image_url: Option<String>,
    pub archived: Option<bool>,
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

    /// Primary admin: earliest-created user. Vendor orders by `created_at`
    /// (models/users.py:751-758); Dokk orders by uuid v7 id until the users
    /// table grows a `created_at` column.
    async fn get_first_user(&self) -> Result<Option<AdminUserRecord>, crate::error::ServerError>;
    async fn get_admin_user(
        &self,
        id: Uuid,
    ) -> Result<Option<AdminUserRecord>, crate::error::ServerError>;
    async fn list_admin_users(&self) -> Result<Vec<AdminUserRecord>, crate::error::ServerError>;
    async fn update_user(
        &self,
        id: Uuid,
        update: UserUpdate,
    ) -> Result<Option<AdminUserRecord>, crate::error::ServerError>;
    async fn delete_user(&self, id: Uuid) -> Result<bool, crate::error::ServerError>;
    /// Global `config`-table key/value access for `/api/v1/auths/admin/config`;
    /// moves to a dedicated `ConfigStore` when the configs domain lands one.
    async fn get_config(&self, key: &str) -> Result<Option<Value>, crate::error::ServerError>;
    async fn set_config(&self, key: &str, value: &Value) -> Result<(), crate::error::ServerError>;
}
