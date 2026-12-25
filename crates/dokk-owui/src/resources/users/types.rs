//! Wire types for the `users` domain (contract slice `docs/api/domains/users.json`).

use serde::{Deserialize, Serialize};

/// One user row — Dokk subset of vendor `UserModel` (`models/users.py:194-228`).
/// `archived_at` is Unix **SECONDS**.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct UserRow {
    pub id: String,
    pub email: String,
    pub name: String,
    pub role: String,
    pub profile_image_url: Option<String>,
    /// Epoch **SECONDS**; `None` = active.
    pub archived_at: Option<i64>,
}

/// List-entry row: `UserRow` + group/team id lists
/// (vendor `UserGroupIdsModel`, `models/users.py:303-305`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct UserListEntry {
    #[serde(flatten)]
    pub user: UserRow,
    pub group_ids: Vec<String>,
    pub team_ids: Vec<String>,
}

/// `GET /api/v1/users/` response (`models/users.py:317-319`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct UserListResponse {
    /// One page (`PAGE_ITEM_COUNT` = 30).
    pub users: Vec<UserListEntry>,
    pub total: i64,
}

/// Query parameters for `GET /api/v1/users/`. All fields optional.
#[derive(Debug, Clone, Default)]
#[allow(missing_docs)]
pub struct UserListQuery<'a> {
    pub query: Option<&'a str>,
    pub order_by: Option<&'a str>,
    pub direction: Option<&'a str>,
    pub page: Option<u32>,
    pub role: Option<&'a str>,
    pub group_id: Option<&'a str>,
    pub archived: Option<bool>,
}

/// `POST /api/v1/users/{user_id}/update` body (`models/users.py:384-401`).
/// All fields optional; unset fields are omitted from the wire payload.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct UserUpdateForm {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_image_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
}

/// Dokk-owned subset of vendor `AdminConfig` (`routers/auths.py:124-181`).
///
/// `sessions_revoked` appears only in POST responses (`false` always — Dokk has no MFA).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct UserAdminConfig {
    #[serde(rename = "SHOW_ADMIN_DETAILS", skip_serializing_if = "Option::is_none")]
    pub show_admin_details: Option<bool>,
    #[serde(rename = "ADMIN_EMAIL", skip_serializing_if = "Option::is_none")]
    pub admin_email: Option<serde_json::Value>,
    #[serde(rename = "WEBUI_URL", skip_serializing_if = "Option::is_none")]
    pub webui_url: Option<String>,
    #[serde(rename = "ENABLE_LOGIN_FORM", skip_serializing_if = "Option::is_none")]
    pub enable_login_form: Option<bool>,
    #[serde(rename = "ENABLE_SIGNUP", skip_serializing_if = "Option::is_none")]
    pub enable_signup: Option<bool>,
    #[serde(rename = "DEFAULT_USER_ROLE", skip_serializing_if = "Option::is_none")]
    pub default_user_role: Option<String>,
    #[serde(rename = "ENABLE_FOLDERS", skip_serializing_if = "Option::is_none")]
    pub enable_folders: Option<bool>,
    #[serde(rename = "sessions_revoked", default)]
    pub sessions_revoked: bool,
}
