use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateFolderRequest {
    pub name: String,
    pub parent_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateFolderRequest {
    pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateFolderParentRequest {
    pub parent_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateFolderExpandedRequest {
    pub is_expanded: bool,
}

#[derive(Debug, Deserialize)]
pub struct DeleteFolderQuery {
    pub delete_contents: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct FolderResponse {
    pub id: Uuid,
    pub user_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub name: String,
    pub is_expanded: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<crate::store::FolderRecord> for FolderResponse {
    fn from(r: crate::store::FolderRecord) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            parent_id: r.parent_id,
            name: r.name,
            is_expanded: r.is_expanded,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}
