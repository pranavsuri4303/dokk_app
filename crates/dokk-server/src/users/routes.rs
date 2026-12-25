//! Users admin surface: list/detail/update/delete/archive/restore plus
//! `/api/v1/auths/admin/config`.
//!
//! Vendor: `routers/users.py` (mounted `/api/v1/users`, main.py:816) and
//! `routers/auths.py:1297-1468`. Vendor `get_admin_user` answers 401 for a
//! non-admin (utils/auth.py:678-684); Dokk answers 403 for an authenticated
//! non-admin and 401 only when unauthenticated.

#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]

use std::sync::atomic::Ordering;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Json;
use axum::routing::{any, get, post};
use axum::Router;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::auth::passwords;
use crate::error::ServerError;
use crate::store::users::{AdminUserRecord, UserUpdate};
use crate::users::types::{
    admin_config_defaults, select_users, valid_email, validate_admin_config_update, validate_role,
    ListUsersQuery, UpdateUserRequest, UserListResponse, UserResponse, ADMIN_CONFIG_FIELDS,
};

/// Users admin routes plus R6 stubs for the rest of the vendor users router.
/// Integrator: `.merge(crate::users::routes::router())` in `app.rs` before
/// `.with_state(state)`.
pub fn router() -> Router<AppState> {
    let mut r = Router::new()
        .route("/api/v1/users/", get(list_users))
        .route("/api/v1/users/{user_id}", get(get_user).delete(delete_user))
        .route("/api/v1/users/{user_id}/update", post(update_user))
        .route("/api/v1/users/{user_id}/archive", post(archive_user))
        .route("/api/v1/users/{user_id}/restore", post(restore_user))
        .route(
            "/api/v1/auths/admin/config",
            get(get_admin_config).post(update_admin_config),
        );
    for path in STUB_ROUTES {
        r = r.route(path, any(stub_not_implemented));
    }
    r
}

/// Vendor users-router endpoints owned by later lanes (routers/users.py).
const STUB_ROUTES: &[&str] = &[
    "/api/v1/users/all",
    "/api/v1/users/search",
    "/api/v1/users/groups",
    "/api/v1/users/permissions",
    "/api/v1/users/default/permissions",
    "/api/v1/users/default/permissions/defaults",
    "/api/v1/users/user/settings",
    "/api/v1/users/user/settings/update",
    "/api/v1/users/user/status",
    "/api/v1/users/user/status/update",
    "/api/v1/users/user/profile/banner",
    "/api/v1/users/user/info",
    "/api/v1/users/user/variables",
    "/api/v1/users/user/variables/update",
    "/api/v1/users/user/info/update",
    "/api/v1/users/usage",
    "/api/v1/users/usage/daily",
    "/api/v1/users/{user_id}/info",
    "/api/v1/users/{user_id}/oauth/sessions",
    "/api/v1/users/{user_id}/profile/image",
    "/api/v1/users/{user_id}/profile/banner",
    "/api/v1/users/{user_id}/active",
    "/api/v1/users/{user_id}/sessions/revoke",
    "/api/v1/users/{user_id}/api_key/rotate",
    "/api/v1/users/{user_id}/api_key",
    "/api/v1/users/{user_id}/groups",
    "/api/v1/users/{user_id}/preview",
];

async fn stub_not_implemented() -> (StatusCode, Json<Value>) {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(
            serde_json::json!({"error": "Not implemented: users endpoint reserved for a future lane."}),
        ),
    )
}

/// Resolve the caller and require the admin role (vendor `get_admin_user`).
async fn admin_guard(state: &AppState, auth: &AuthUser) -> Result<AdminUserRecord, ServerError> {
    let caller = state
        .stores
        .users
        .get_admin_user(auth.user_id)
        .await?
        .ok_or_else(|| ServerError::Unauthorized("authentication required".into()))?;
    if caller.archived_at.is_some() {
        return Err(ServerError::Unauthorized("account archived".into()));
    }
    if caller.role != "admin" {
        return Err(ServerError::Forbidden("admin permission required".into()));
    }
    Ok(caller)
}

async fn list_users(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<ListUsersQuery>,
) -> Result<Json<UserListResponse>, ServerError> {
    admin_guard(&state, &auth).await?;
    let all = state.stores.users.list_admin_users().await?;
    let (rows, total) = select_users(all, &query);
    Ok(Json(UserListResponse {
        users: rows.into_iter().map(Into::into).collect(),
        total,
    }))
}

async fn get_user(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(user_id): Path<Uuid>,
) -> Result<Json<UserResponse>, ServerError> {
    admin_guard(&state, &auth).await?;
    let user = state
        .stores
        .users
        .get_admin_user(user_id)
        .await?
        .ok_or_else(|| ServerError::NotFound("user not found".into()))?;
    Ok(Json(user.into()))
}

async fn update_user(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(user_id): Path<Uuid>,
    Json(body): Json<UpdateUserRequest>,
) -> Result<Json<UserResponse>, ServerError> {
    let caller = admin_guard(&state, &auth).await?;
    // Primary-admin protections (routers/users.py:1152-1169).
    if let Some(first) = state.stores.users.get_first_user().await? {
        if first.id == user_id {
            if caller.id != user_id {
                return Err(ServerError::Forbidden(
                    "cannot modify the primary admin".into(),
                ));
            }
            if body.role.as_deref().is_some_and(|r| r != "admin") {
                return Err(ServerError::Forbidden(
                    "cannot demote the primary admin".into(),
                ));
            }
        }
    }
    let target = state
        .stores
        .users
        .get_admin_user(user_id)
        .await?
        .ok_or_else(|| ServerError::NotFound("user not found".into()))?;

    let role = match body.role {
        Some(role) => {
            validate_role(&role)?;
            Some(role)
        }
        None => None,
    };
    let email = match body.email {
        Some(raw) => {
            let email = raw.trim().to_lowercase();
            if email != target.email {
                if !valid_email(&email) {
                    return Err(ServerError::InvalidRequest("invalid email format".into()));
                }
                if state
                    .stores
                    .users
                    .get_user_by_email(&email)
                    .await?
                    .is_some()
                {
                    return Err(ServerError::InvalidRequest("email already taken".into()));
                }
            }
            Some(email)
        }
        None => None,
    };
    if let Some(password) = body.password {
        if password.chars().count() < 8 {
            return Err(ServerError::InvalidRequest(
                "password must be at least 8 characters".into(),
            ));
        }
        let hash = passwords::hash_password(&password)
            .map_err(|_| ServerError::Internal("password hashing failed".into()))?;
        // Upsert bumps credential.version, invalidating the target's sessions
        // (routers/users.py:1197-1207).
        state
            .stores
            .credentials
            .upsert_credential(user_id, &hash)
            .await?;
    }
    let updated = state
        .stores
        .users
        .update_user(
            user_id,
            UserUpdate {
                role,
                name: body.name,
                email,
                profile_image_url: body.profile_image_url,
                archived: None,
            },
        )
        .await?
        .ok_or_else(|| ServerError::NotFound("user not found".into()))?;
    Ok(Json(updated.into()))
}

async fn delete_user(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(user_id): Path<Uuid>,
) -> Result<Json<bool>, ServerError> {
    let caller = admin_guard(&state, &auth).await?;
    if let Some(first) = state.stores.users.get_first_user().await? {
        if first.id == user_id {
            return Err(ServerError::Forbidden(
                "cannot delete the primary admin".into(),
            ));
        }
    }
    if caller.id == user_id {
        return Err(ServerError::Forbidden("cannot delete yourself".into()));
    }
    if !state.stores.users.delete_user(user_id).await? {
        return Err(ServerError::NotFound("user not found".into()));
    }
    Ok(Json(true))
}

async fn archive_user(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(user_id): Path<Uuid>,
) -> Result<Json<UserResponse>, ServerError> {
    set_archived(&state, &auth, user_id, true).await
}

async fn restore_user(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(user_id): Path<Uuid>,
) -> Result<Json<UserResponse>, ServerError> {
    set_archived(&state, &auth, user_id, false).await
}

/// Shared archive/restore (routers/users.py:1330-1355).
async fn set_archived(
    state: &AppState,
    auth: &AuthUser,
    user_id: Uuid,
    archived: bool,
) -> Result<Json<UserResponse>, ServerError> {
    let caller = admin_guard(state, auth).await?;
    if caller.id == user_id {
        return Err(ServerError::Forbidden(
            "cannot modify your own account".into(),
        ));
    }
    if let Some(first) = state.stores.users.get_first_user().await? {
        if first.id == user_id {
            return Err(ServerError::Forbidden(
                "cannot modify the primary admin".into(),
            ));
        }
    }
    let target = state
        .stores
        .users
        .get_admin_user(user_id)
        .await?
        .ok_or_else(|| ServerError::NotFound("user not found".into()))?;
    if target.archived_at.is_some() == archived {
        return Ok(Json(target.into()));
    }
    let updated = state
        .stores
        .users
        .update_user(
            user_id,
            UserUpdate {
                archived: Some(archived),
                ..Default::default()
            },
        )
        .await?
        .ok_or_else(|| ServerError::NotFound("user not found".into()))?;
    if archived {
        // Vendor revokes sessions on archive (models/users.py:902-907); Dokk
        // bumps the credential version so stamped sessions die (middleware.rs).
        let _ = state.stores.credentials.bump_version(user_id).await?;
    }
    Ok(Json(updated.into()))
}

async fn get_admin_config(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Value>, ServerError> {
    admin_guard(&state, &auth).await?;
    Ok(Json(Value::Object(load_admin_config(&state).await?)))
}

async fn update_admin_config(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<Value>,
) -> Result<Json<Value>, ServerError> {
    admin_guard(&state, &auth).await?;
    for (field, key, value) in validate_admin_config_update(&body)? {
        state
            .stores
            .configs
            .upsert(vec![(key.to_string(), value.clone())])
            .await?;
        if field == "ENABLE_SIGNUP" {
            if let Some(enabled) = value.as_bool() {
                state.signup_enabled.store(enabled, Ordering::SeqCst);
            }
        }
    }
    let mut out = load_admin_config(&state).await?;
    // Vendor always returns sessions_revoked (auths.py:1468); MFA is absent.
    out.insert("sessions_revoked".into(), Value::Bool(false));
    Ok(Json(Value::Object(out)))
}

async fn load_admin_config(state: &AppState) -> Result<Map<String, Value>, ServerError> {
    let defaults = admin_config_defaults(
        state.signup_enabled.load(Ordering::SeqCst),
        &state.default_user_role,
    );
    let mut out = Map::new();
    for (field, key) in ADMIN_CONFIG_FIELDS {
        let value = match state.stores.configs.get(key).await? {
            Some(record) => record.value,
            None => defaults.get(field).cloned().unwrap_or(Value::Null),
        };
        out.insert(field.to_string(), value);
    }
    Ok(out)
}
