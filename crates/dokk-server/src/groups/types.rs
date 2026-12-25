#![allow(missing_docs)]
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::store::{GroupRecord, GroupSummary};

#[derive(Debug, Deserialize)]
pub struct ListGroupsQuery {
    #[serde(default)]
    pub share: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CreateGroupRequest {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub parent_group_id: Option<Uuid>,
    #[serde(default)]
    pub permissions: Option<Value>,
}

#[allow(clippy::option_option)]
fn double_option<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<Uuid>>, D::Error> {
    Option::<Uuid>::deserialize(d).map(Some)
}

/// `parent_group_id` is tri-state: omitted = keep, `null` = root, id = set.
#[derive(Debug, Deserialize)]
pub struct UpdateGroupRequest {
    pub name: String,
    pub description: String,
    #[serde(default, deserialize_with = "double_option")]
    #[allow(clippy::option_option)]
    pub parent_group_id: Option<Option<Uuid>>,
    #[serde(default)]
    pub permissions: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct UserIdsRequest {
    #[serde(default)]
    pub user_ids: Option<Vec<Uuid>>,
}

#[derive(Debug, Serialize)]
pub struct GroupResponse {
    pub id: Uuid,
    pub user_id: Uuid,
    pub parent_group_id: Option<Uuid>,
    pub name: String,
    pub description: String,
    pub permissions: Option<Value>,
    pub data: Option<Value>,
    pub meta: Option<Value>,
    pub member_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl GroupResponse {
    #[must_use]
    pub fn new(g: GroupRecord, member_count: i64) -> Self {
        Self {
            id: g.id,
            user_id: g.user_id,
            parent_group_id: g.parent_group_id,
            name: g.name,
            description: g.description,
            permissions: g.permissions,
            // groups.data / groups.meta columns are not in migration 0001 yet.
            data: None,
            meta: None,
            member_count,
            created_at: g.created_at.timestamp(),
            updated_at: g.updated_at.timestamp(),
        }
    }
}

impl From<GroupSummary> for GroupResponse {
    fn from(s: GroupSummary) -> Self {
        Self::new(s.group, s.member_count)
    }
}

#[derive(Debug, Serialize)]
pub struct GroupInfoResponse {
    pub id: Uuid,
    pub user_id: Uuid,
    pub parent_group_id: Option<Uuid>,
    pub name: String,
    pub description: String,
    pub member_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl GroupInfoResponse {
    #[must_use]
    pub fn new(g: GroupRecord, member_count: i64) -> Self {
        Self {
            id: g.id,
            user_id: g.user_id,
            parent_group_id: g.parent_group_id,
            name: g.name,
            description: g.description,
            member_count,
            created_at: g.created_at.timestamp(),
            updated_at: g.updated_at.timestamp(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct GroupExportResponse {
    #[serde(flatten)]
    pub group: GroupResponse,
    pub user_ids: Vec<Uuid>,
}
