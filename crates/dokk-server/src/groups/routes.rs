#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Json;
use chrono::Utc;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::groups::types::{
    CreateGroupRequest, GroupExportResponse, GroupInfoResponse, GroupResponse, ListGroupsQuery,
    UpdateGroupRequest, UserIdsRequest,
};
use crate::store::{GroupRecord, GroupUpdate, UserRecord};

async fn verified_user(state: &AppState, auth: &AuthUser) -> Result<UserRecord, ServerError> {
    let user = state
        .stores
        .users
        .get_user(auth.user_id)
        .await?
        .ok_or_else(|| {
            ServerError::Unauthorized("You do not have permission to access this resource.".into())
        })?;
    if !matches!(user.role.as_str(), "user" | "admin") {
        return Err(ServerError::Unauthorized(
            "You do not have permission to access this resource.".into(),
        ));
    }
    Ok(user)
}

async fn admin_user(state: &AppState, auth: &AuthUser) -> Result<UserRecord, ServerError> {
    let user = verified_user(state, auth).await?;
    if user.role != "admin" {
        // Vendor answers 401 ACCESS_PROHIBITED (utils/auth.py:678-684); Dokk normalizes to 403.
        return Err(ServerError::Forbidden(
            "You do not have permission to access this resource.".into(),
        ));
    }
    Ok(user)
}

async fn get_or_404(state: &AppState, id: Uuid) -> Result<GroupRecord, ServerError> {
    state
        .stores
        .groups
        .get_group(id)
        .await?
        .ok_or_else(|| ServerError::NotFound("group not found".into()))
}

async fn validate_parent(
    state: &AppState,
    group_id: Option<Uuid>,
    parent_id: Option<Uuid>,
) -> Result<(), ServerError> {
    let Some(parent_id) = parent_id else {
        return Ok(());
    };
    if state.stores.groups.get_group(parent_id).await?.is_none() {
        return Err(ServerError::NotFound("Parent group not found.".into()));
    }
    if let Some(gid) = group_id {
        if state
            .stores
            .groups
            .ancestor_ids(parent_id)
            .await?
            .contains(&gid)
        {
            return Err(ServerError::InvalidRequest(
                "A group cannot be its own parent or a descendant of itself.".into(),
            ));
        }
    }
    Ok(())
}

fn validate_name(name: &str) -> Result<String, ServerError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(ServerError::InvalidRequest(
            "Group name cannot be empty.".into(),
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_permissions(permissions: Option<&Value>) -> Result<(), ServerError> {
    if permissions.is_some_and(|v| !v.is_object()) {
        return Err(ServerError::InvalidRequest(
            "permissions must be a JSON object.".into(),
        ));
    }
    Ok(())
}

fn not_implemented(message: &str) -> (StatusCode, Json<Value>) {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(json!({"error": format!("NotImplemented: {message}")})),
    )
}

pub async fn list_groups(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<ListGroupsQuery>,
) -> Result<Json<Vec<GroupResponse>>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let groups = if user.role == "admin" {
        state.stores.groups.list_groups(None).await?
    } else if query.share == Some(false) {
        // groups.data.config.share is pending migration DDL: no share=false rows exist.
        Vec::new()
    } else {
        state.stores.groups.list_groups(Some(user.id)).await?
    };
    Ok(Json(groups.into_iter().map(GroupResponse::from).collect()))
}

pub async fn create_group(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CreateGroupRequest>,
) -> Result<Json<GroupResponse>, ServerError> {
    let user = admin_user(&state, &auth).await?;
    let name = validate_name(&body.name)?;
    validate_permissions(body.permissions.as_ref())?;
    validate_parent(&state, None, body.parent_group_id).await?;
    let now = Utc::now();
    let record = GroupRecord {
        id: Uuid::now_v7(),
        parent_group_id: body.parent_group_id,
        user_id: user.id,
        name,
        description: body.description,
        permissions: body.permissions,
        created_at: now,
        updated_at: now,
    };
    let created = state.stores.groups.create_group(record).await?;
    Ok(Json(GroupResponse::new(created, 0)))
}

pub async fn get_group(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<GroupResponse>, ServerError> {
    let _ = admin_user(&state, &auth).await?;
    let group = get_or_404(&state, id).await?;
    let count = state.stores.groups.member_count(id).await?;
    Ok(Json(GroupResponse::new(group, count)))
}

pub async fn get_group_info(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<GroupInfoResponse>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let group = get_or_404(&state, id).await?;
    if user.role != "admin" && !state.stores.groups.user_is_member(id, user.id).await? {
        // Dokk hides group existence from non-members (vendor leaks info to any verified user).
        return Err(ServerError::NotFound("group not found".into()));
    }
    let count = state.stores.groups.member_count(id).await?;
    Ok(Json(GroupInfoResponse::new(group, count)))
}

pub async fn export_group(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<GroupExportResponse>, ServerError> {
    let _ = admin_user(&state, &auth).await?;
    let group = get_or_404(&state, id).await?;
    let member_count = state.stores.groups.member_count(id).await?;
    let user_ids = state.stores.groups.list_member_ids(id).await?;
    Ok(Json(GroupExportResponse {
        group: GroupResponse::new(group, member_count),
        user_ids,
    }))
}

pub async fn update_group(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateGroupRequest>,
) -> Result<Json<GroupResponse>, ServerError> {
    let _ = admin_user(&state, &auth).await?;
    let _ = get_or_404(&state, id).await?;
    let name = validate_name(&body.name)?;
    validate_permissions(body.permissions.as_ref())?;
    if let Some(parent) = body.parent_group_id {
        validate_parent(&state, Some(id), parent).await?;
    }
    let update = GroupUpdate {
        name,
        description: body.description,
        parent_group_id: body.parent_group_id,
        permissions: body.permissions,
    };
    let updated = state.stores.groups.update_group(id, update).await?;
    let count = state.stores.groups.member_count(id).await?;
    Ok(Json(GroupResponse::new(updated, count)))
}

pub async fn add_users(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UserIdsRequest>,
) -> Result<Json<GroupResponse>, ServerError> {
    let _ = admin_user(&state, &auth).await?;
    let mut valid = Vec::new();
    for uid in body.user_ids.unwrap_or_default() {
        if state.stores.users.get_user(uid).await?.is_some() {
            valid.push(uid);
        }
    }
    let group = state.stores.groups.add_members(id, &valid).await?;
    let count = state.stores.groups.member_count(id).await?;
    Ok(Json(GroupResponse::new(group, count)))
}

pub async fn remove_users(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UserIdsRequest>,
) -> Result<Json<GroupResponse>, ServerError> {
    let _ = admin_user(&state, &auth).await?;
    let group = state
        .stores
        .groups
        .remove_members(id, &body.user_ids.unwrap_or_default())
        .await?;
    let count = state.stores.groups.member_count(id).await?;
    Ok(Json(GroupResponse::new(group, count)))
}

pub async fn delete_group(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<bool>, ServerError> {
    let _ = admin_user(&state, &auth).await?;
    if !state.stores.groups.delete_group(id).await? {
        return Err(ServerError::NotFound("group not found".into()));
    }
    state
        .stores
        .access_grants
        .delete_grants_for_principal("group", &id.to_string())
        .await?;
    Ok(Json(true))
}

pub async fn list_group_users(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(_id): Path<Uuid>,
) -> Result<(StatusCode, Json<Value>), ServerError> {
    let _ = admin_user(&state, &auth).await?;
    Ok(not_implemented(
        "group user listing (POST /api/v1/groups/id/{id}/users) requires the users domain UserInfoResponse",
    ))
}

pub async fn preview_group_access(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(_id): Path<Uuid>,
) -> Result<(StatusCode, Json<Value>), ServerError> {
    let _ = admin_user(&state, &auth).await?;
    Ok(not_implemented(
        "group access preview requires models/knowledge/tools stores and config permissions",
    ))
}

pub async fn inspect_group_members(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(_id): Path<Uuid>,
) -> Result<(StatusCode, Json<Value>), ServerError> {
    let _ = admin_user(&state, &auth).await?;
    Ok(not_implemented(
        "group member inspection requires inherited membership and users domain",
    ))
}
