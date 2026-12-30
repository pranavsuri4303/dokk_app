//! Wire types for the `groups` domain.
//!
//! All timestamps (`created_at`, `updated_at`) are Unix **SECONDS**.

use serde::{Deserialize, Serialize};

/// Full group row + direct member count.
/// Vendor `GroupResponse` (`models/groups.py:104-105`; `routers/groups.py:85-88`).
/// Timestamps are Unix SECONDS.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct GroupResponse {
    pub id: String,
    pub user_id: String,
    #[serde(default)]
    pub parent_group_id: Option<String>,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub data: Option<serde_json::Value>,
    #[serde(default)]
    pub meta: Option<serde_json::Value>,
    #[serde(default)]
    pub permissions: Option<serde_json::Value>,
    /// Unix SECONDS.
    pub created_at: i64,
    /// Unix SECONDS.
    pub updated_at: i64,
    /// Direct member count (`models/groups.py:522-525`).
    #[serde(default)]
    pub member_count: Option<i64>,
}

/// Reduced group view for `/info` — no permissions, data, or meta.
/// Vendor `GroupInfoResponse` (`models/groups.py:108-116`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct GroupInfoResponse {
    pub id: String,
    pub user_id: String,
    #[serde(default)]
    pub parent_group_id: Option<String>,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub member_count: Option<i64>,
    /// Unix SECONDS.
    pub created_at: i64,
    /// Unix SECONDS.
    pub updated_at: i64,
}

/// Group with direct member ids — vendor `GroupExportResponse` (`routers/groups.py:142-144`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct GroupExportResponse {
    #[serde(flatten)]
    pub group: GroupResponse,
    pub user_ids: Vec<String>,
}

/// Create body — vendor `GroupForm` (`models/groups.py:119-147`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct GroupCreateForm {
    pub name: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_group_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permissions: Option<serde_json::Value>,
    /// Not persisted by the owned server until the groups.data column lands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

/// Update body — vendor `GroupUpdateForm` (`models/groups.py:154-155`).
///
/// `parent_group_id` is tri-state: `None` = omit (keep), `Some(None)` = `null`
/// (set to root), `Some(Some(id))` = set parent. Matches the server's
/// `double_option` deserializer (`types.rs:21-25`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct GroupUpdateForm {
    pub name: String,
    pub description: String,
    /// Tri-state parent: absent = keep, null = root, id = reparent.
    #[allow(clippy::option_option)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_group_id: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permissions: Option<serde_json::Value>,
    /// Not persisted by the owned server until the groups.data column lands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}
