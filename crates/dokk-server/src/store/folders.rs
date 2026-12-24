#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderRecord {
    pub id: Uuid,
    pub user_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub name: String,
    pub is_expanded: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[async_trait]
pub trait FolderStore: Send + Sync {
    async fn get_folder(&self, id: Uuid)
        -> Result<Option<FolderRecord>, crate::error::ServerError>;
    async fn get_folder_owned(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<FolderRecord>, crate::error::ServerError>;
    async fn list_folders(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<FolderRecord>, crate::error::ServerError>;
    async fn create_folder(
        &self,
        record: FolderRecord,
    ) -> Result<FolderRecord, crate::error::ServerError>;
    async fn update_folder(
        &self,
        id: Uuid,
        user_id: Uuid,
        name: Option<String>,
    ) -> Result<FolderRecord, crate::error::ServerError>;
    async fn update_folder_parent(
        &self,
        id: Uuid,
        user_id: Uuid,
        parent_id: Option<Uuid>,
    ) -> Result<FolderRecord, crate::error::ServerError>;
    async fn update_folder_expanded(
        &self,
        id: Uuid,
        user_id: Uuid,
        is_expanded: bool,
    ) -> Result<FolderRecord, crate::error::ServerError>;
    async fn delete_folder(
        &self,
        id: Uuid,
        user_id: Uuid,
    ) -> Result<bool, crate::error::ServerError>;
    async fn check_name_unique(
        &self,
        user_id: Uuid,
        parent_id: Option<Uuid>,
        name: &str,
        exclude_id: Option<Uuid>,
    ) -> Result<bool, crate::error::ServerError>;
}
