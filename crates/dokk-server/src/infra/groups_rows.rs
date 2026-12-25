#![allow(missing_docs)]
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::store::{AccessGrantRecord, GroupRecord, GroupSummary};

#[derive(Debug, sqlx::FromRow)]
pub struct GroupRow {
    pub id: Uuid,
    pub parent_group_id: Option<Uuid>,
    pub user_id: Uuid,
    pub name: String,
    pub description: String,
    pub permissions: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<GroupRow> for GroupRecord {
    fn from(r: GroupRow) -> Self {
        Self {
            id: r.id,
            parent_group_id: r.parent_group_id,
            user_id: r.user_id,
            name: r.name,
            description: r.description,
            permissions: r.permissions,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct GroupSummaryRow {
    pub id: Uuid,
    pub parent_group_id: Option<Uuid>,
    pub user_id: Uuid,
    pub name: String,
    pub description: String,
    pub permissions: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub member_count: i64,
}

impl From<GroupSummaryRow> for GroupSummary {
    fn from(r: GroupSummaryRow) -> Self {
        Self {
            group: GroupRecord {
                id: r.id,
                parent_group_id: r.parent_group_id,
                user_id: r.user_id,
                name: r.name,
                description: r.description,
                permissions: r.permissions,
                created_at: r.created_at,
                updated_at: r.updated_at,
            },
            member_count: r.member_count,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct AccessGrantRow {
    pub id: Uuid,
    pub resource_type: String,
    pub resource_id: String,
    pub principal_type: String,
    pub principal_id: String,
    pub permission: String,
    pub created_at: DateTime<Utc>,
}

impl From<AccessGrantRow> for AccessGrantRecord {
    fn from(r: AccessGrantRow) -> Self {
        Self {
            id: r.id,
            resource_type: r.resource_type,
            resource_id: r.resource_id.parse().unwrap_or_default(),
            principal_type: r.principal_type,
            principal_id: r.principal_id,
            permission: r.permission,
            created_at: r.created_at,
        }
    }
}
