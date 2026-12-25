//! Wire types and pure helpers for the users/admin domain (vendor
//! `models/users.py:194-401`, `routers/users.py:91-148`).

#![allow(missing_docs)]

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::users::AdminUserRecord;

/// Page size of the vendor user listing (routers/users.py:88).
pub const PAGE_ITEM_COUNT: usize = 30;

/// Dokk subset of vendor `UserModel` (models/users.py:194-228): the columns
/// the owned server's users table carries today.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct UserResponse {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub role: String,
    pub profile_image_url: Option<String>,
    /// Unix seconds; vendor `archived_at` is an int epoch (models/users.py:223).
    pub archived_at: Option<i64>,
}

impl From<AdminUserRecord> for UserResponse {
    fn from(u: AdminUserRecord) -> Self {
        Self {
            id: u.id,
            email: u.email,
            name: u.name,
            role: u.role,
            profile_image_url: u.profile_image_url,
            archived_at: u.archived_at.map(|t| t.timestamp()),
        }
    }
}

/// List row: `UserModel` + `group_ids`/`team_ids` (models/users.py:303-305).
#[derive(Debug, Serialize)]
pub struct UserListEntry {
    #[serde(flatten)]
    pub user: UserResponse,
    /// Groups domain is not implemented; always empty.
    pub group_ids: Vec<String>,
    pub team_ids: Vec<String>,
}

impl From<AdminUserRecord> for UserListEntry {
    fn from(u: AdminUserRecord) -> Self {
        Self {
            user: u.into(),
            group_ids: Vec::new(),
            team_ids: Vec::new(),
        }
    }
}

/// `GET /api/v1/users/` response (models/users.py:317-319).
#[derive(Debug, Serialize)]
pub struct UserListResponse {
    pub users: Vec<UserListEntry>,
    pub total: i64,
}

/// `POST /api/v1/users/{user_id}/update` body (models/users.py:384-401).
#[derive(Debug, Default, Deserialize)]
pub struct UpdateUserRequest {
    pub role: Option<String>,
    pub name: Option<String>,
    pub email: Option<String>,
    pub profile_image_url: Option<String>,
    pub password: Option<String>,
}

/// `GET /api/v1/users/` query (routers/users.py:92-99).
#[derive(Debug, Default, Deserialize)]
pub struct ListUsersQuery {
    pub query: Option<String>,
    pub order_by: Option<String>,
    pub direction: Option<String>,
    pub page: Option<i64>,
    pub role: Option<String>,
    /// Groups domain is not implemented; accepted and ignored.
    pub group_id: Option<String>,
    pub archived: Option<bool>,
}

/// Apply vendor list filters, sort and 30-per-page pagination
/// (routers/users.py:105-148; models/users.py:575-718). Returns (rows on this
/// page, total before paging).
#[must_use]
pub fn select_users(
    mut users: Vec<AdminUserRecord>,
    q: &ListUsersQuery,
) -> (Vec<AdminUserRecord>, i64) {
    let needle = q
        .query
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);
    let role = q.role.as_deref().filter(|s| !s.is_empty());
    users.retain(|u| {
        needle.as_ref().is_none_or(|n| {
            u.name.to_lowercase().contains(n.as_str())
                || u.email.to_lowercase().contains(n.as_str())
        }) && role.is_none_or(|r| u.role == r)
            && q.archived.is_none_or(|a| u.archived_at.is_some() == a)
    });
    let asc = q.direction.as_deref() == Some("asc");
    users.sort_by(|a, b| match q.order_by.as_deref() {
        Some("name") => key_order(&a.name, &b.name, asc, a.id, b.id),
        Some("email") => key_order(&a.email, &b.email, asc, a.id, b.id),
        Some("role") => key_order(&a.role, &b.role, asc, a.id, b.id),
        // Unfiltered: newest first (uuid v7 ids are time-ordered) stands in for
        // vendor created_at DESC (models/users.py:698-699); else id asc (:701).
        _ if needle.is_none() && role.is_none() && q.archived.is_none() => b.id.cmp(&a.id),
        _ => a.id.cmp(&b.id),
    });
    let total = i64::try_from(users.len()).unwrap_or(i64::MAX);
    let page = q.page.unwrap_or(1).max(1);
    let skip = usize::try_from(page - 1)
        .unwrap_or(usize::MAX)
        .saturating_mul(PAGE_ITEM_COUNT);
    let rows = users.into_iter().skip(skip).take(PAGE_ITEM_COUNT).collect();
    (rows, total)
}

fn key_order(a: &str, b: &str, asc: bool, a_id: Uuid, b_id: Uuid) -> Ordering {
    let base = a.cmp(b);
    (if asc { base } else { base.reverse() }).then_with(|| a_id.cmp(&b_id))
}

/// Roles accepted by the `users_role_check` DB constraint
/// (`migrations/0001_initial.sql:16`).
pub fn validate_role(role: &str) -> Result<(), ServerError> {
    if matches!(role, "admin" | "user" | "pending") {
        Ok(())
    } else {
        Err(ServerError::InvalidRequest("invalid role".into()))
    }
}

/// Mirrors `auth::account::valid_email` (vendor `validate_email_format`).
#[must_use]
pub fn valid_email(email: &str) -> bool {
    if email.chars().any(char::is_whitespace) {
        return false;
    }
    let mut parts = email.split('@');
    let local = parts.next().unwrap_or("");
    let domain = parts.next().unwrap_or("");
    if parts.next().is_some() || local.is_empty() || domain.is_empty() {
        return false;
    }
    domain == "localhost"
        || (domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
            && !domain.contains(".."))
}

/// Dokk admin-config subset: wire field ↔ config-table key (vendor
/// `ADMIN_CONFIG_KEYS`, routers/auths.py:124-181). Keys without a Dokk-owned
/// consumer yet (MFA, channels, automations, …) wait for their domain.
pub const ADMIN_CONFIG_FIELDS: [(&str, &str); 7] = [
    ("SHOW_ADMIN_DETAILS", "auth.admin.show"),
    ("ADMIN_EMAIL", "auth.admin.email"),
    ("WEBUI_URL", "webui.url"),
    ("ENABLE_LOGIN_FORM", "ui.enable_login_form"),
    ("ENABLE_SIGNUP", "ui.enable_signup"),
    ("DEFAULT_USER_ROLE", "ui.default_user_role"),
    ("ENABLE_FOLDERS", "folders.enable"),
];

/// Vendor defaults (config.py:1722,1725,1727,1787,2147,2348,2350); the signup
/// flag and default role follow the running server config.
#[must_use]
pub fn admin_config_defaults(signup_enabled: bool, default_user_role: &str) -> Map<String, Value> {
    [
        ("SHOW_ADMIN_DETAILS", Value::Bool(true)),
        ("ADMIN_EMAIL", Value::Null),
        ("WEBUI_URL", Value::String(String::new())),
        ("ENABLE_LOGIN_FORM", Value::Bool(true)),
        ("ENABLE_SIGNUP", Value::Bool(signup_enabled)),
        (
            "DEFAULT_USER_ROLE",
            Value::String(default_user_role.to_string()),
        ),
        ("ENABLE_FOLDERS", Value::Bool(true)),
    ]
    .into_iter()
    .map(|(field, value)| (field.to_string(), value))
    .collect()
}

/// Validate a partial admin-config body. Unknown keys are ignored (vendor
/// pydantic default). Returns (wire field, storage key, value) updates.
pub fn validate_admin_config_update(
    body: &Value,
) -> Result<Vec<(&'static str, &'static str, Value)>, ServerError> {
    let obj = body
        .as_object()
        .ok_or_else(|| ServerError::InvalidRequest("admin config must be a JSON object".into()))?;
    let mut updates = Vec::new();
    for &(field, key) in &ADMIN_CONFIG_FIELDS {
        let Some(value) = obj.get(field) else {
            continue;
        };
        let ok = match field {
            "ADMIN_EMAIL" => value.is_null() || value.is_string(),
            "WEBUI_URL" => value.is_string(),
            "DEFAULT_USER_ROLE" => matches!(value.as_str(), Some("admin" | "user" | "pending")),
            _ => value.is_boolean(),
        };
        if !ok {
            return Err(ServerError::InvalidRequest(format!(
                "invalid value for {field}"
            )));
        }
        updates.push((field, key, value.clone()));
    }
    Ok(updates)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn row(id: u128, role: &str, archived: bool) -> AdminUserRecord {
        let ts = chrono::Utc.timestamp_opt(1_700_000_000, 0).unwrap();
        AdminUserRecord {
            id: Uuid::from_u128(id),
            email: format!("u{id}@test.local"),
            name: format!("User {id}"),
            role: role.into(),
            profile_image_url: None,
            archived_at: archived.then_some(ts),
        }
    }

    #[test]
    fn user_response_serializes_archived_at_as_unix_seconds() {
        let v = serde_json::to_value(UserResponse::from(row(1, "admin", true))).unwrap();
        assert_eq!(v["archived_at"], 1_700_000_000);
        assert_eq!(v["role"], "admin");
        let v = serde_json::to_value(UserListEntry::from(row(2, "user", false))).unwrap();
        assert!(v["archived_at"].is_null());
        assert_eq!(v["group_ids"], serde_json::json!([]));
        assert_eq!(v["team_ids"], serde_json::json!([]));
        assert_eq!(v["email"], "u2@test.local");
    }

    #[test]
    fn select_users_filters_sorts_and_paginates() {
        let users: Vec<_> = (1..=35)
            .map(|i| row(i, if i % 2 == 0 { "user" } else { "pending" }, i == 33))
            .collect();
        let (rows, total) = select_users(users.clone(), &ListUsersQuery::default());
        assert_eq!((rows.len(), total), (30, 35));
        assert_eq!(rows[0].id, Uuid::from_u128(35)); // newest first
        let page2 = ListUsersQuery {
            page: Some(2),
            ..Default::default()
        };
        assert_eq!(select_users(users.clone(), &page2).0.len(), 5);
        let role = ListUsersQuery {
            role: Some("user".into()),
            ..Default::default()
        };
        let (rows, total) = select_users(users.clone(), &role);
        assert_eq!(total, 17);
        assert!(rows.iter().all(|u| u.role == "user"));
        let q = ListUsersQuery {
            query: Some("USER 3".into()),
            ..Default::default()
        };
        let (rows, _) = select_users(users.clone(), &q);
        assert_eq!(rows.len(), 7);
        assert!(rows
            .iter()
            .all(|u| u.name.to_lowercase().contains("user 3")));
        let archived = ListUsersQuery {
            archived: Some(true),
            ..Default::default()
        };
        assert_eq!(select_users(users.clone(), &archived).1, 1);
        let sorted = ListUsersQuery {
            order_by: Some("role".into()),
            direction: Some("asc".into()),
            ..Default::default()
        };
        let (rows, _) = select_users(users, &sorted);
        assert_eq!(rows.len(), 30);
        assert!(rows.first().unwrap().role <= rows.last().unwrap().role);
    }

    #[test]
    fn validation_and_admin_config_helpers() {
        assert!(validate_role("admin").is_ok());
        assert!(validate_role("user").is_ok());
        assert!(validate_role("pending").is_ok());
        assert!(validate_role("root").is_err());
        assert!(valid_email("a@test.local"));
        assert!(!valid_email("no-at"));
        assert!(!valid_email("a@b"));

        let defaults = admin_config_defaults(true, "pending");
        assert_eq!(defaults.len(), 7);
        assert_eq!(defaults["ENABLE_SIGNUP"], serde_json::json!(true));
        assert_eq!(defaults["DEFAULT_USER_ROLE"], serde_json::json!("pending"));
        assert!(defaults["ADMIN_EMAIL"].is_null());

        let updates = validate_admin_config_update(
            &serde_json::json!({"ENABLE_SIGNUP": false, "UNKNOWN": 1}),
        )
        .unwrap();
        assert_eq!(updates.len(), 1);
        assert_eq!(
            (updates[0].0, updates[0].1),
            ("ENABLE_SIGNUP", "ui.enable_signup")
        );
        assert!(
            validate_admin_config_update(&serde_json::json!({"DEFAULT_USER_ROLE": "root"}))
                .is_err()
        );
        assert!(validate_admin_config_update(&serde_json::json!({"ENABLE_SIGNUP": "no"})).is_err());
        assert!(validate_admin_config_update(&serde_json::json!([1])).is_err());
    }
}
