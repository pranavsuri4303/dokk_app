#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use axum::extract::{Path, State};
use axum::response::Json;
use axum::routing::{delete, get, post};
use axum::Router;
use chrono::Utc;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::knowledge::access::{
    grants_for, has_workspace_knowledge, is_admin, merge_meta, meta_value, parse_grant_inputs,
    retrieval, scope_for, strip_knowledge_from_models, validate_meta, verified_user,
};
use crate::knowledge::routes_search::{
    get_owners, list_knowledge, search_knowledge, search_knowledge_files,
};
use crate::knowledge::types::{
    AccessGrantsForm, KnowledgeBaseDto, KnowledgeFilesResponse, KnowledgeForm, KnowledgeResponse,
};
use crate::store::knowledge::{has_read_access, has_write_access, KnowledgeRecord};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/knowledge/", get(list_knowledge))
        .route("/api/v1/knowledge/owners", get(get_owners))
        .route("/api/v1/knowledge/search", get(search_knowledge))
        .route(
            "/api/v1/knowledge/search/files",
            get(search_knowledge_files),
        )
        .route("/api/v1/knowledge/create", post(create_knowledge))
        .route("/api/v1/knowledge/{id}", get(get_knowledge))
        .route("/api/v1/knowledge/{id}/update", post(update_knowledge))
        .route("/api/v1/knowledge/{id}/access/update", post(update_access))
        .route("/api/v1/knowledge/{id}/delete", delete(delete_knowledge))
        .merge(crate::knowledge::routes_files::router())
        .merge(crate::knowledge::routes_batch::router())
        .merge(crate::knowledge::routes_dirs::router())
        .merge(crate::knowledge::stubs::router())
}

/// `GET /api/v1/knowledge/{id}` — `files` is null here (vendor quirk);
/// `write_access` is computed.
pub async fn get_knowledge(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<KnowledgeFilesResponse>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let Some(kid) = Uuid::parse_str(&id).ok() else {
        return Err(ServerError::NotFound("Knowledge base not found.".into()));
    };
    let knowledge = state
        .stores
        .knowledge
        .get_knowledge(kid)
        .await?
        .ok_or_else(|| ServerError::NotFound("Knowledge base not found.".into()))?;
    let scope = scope_for(&state, &user).await?;
    let grants = grants_for(&state, kid).await?;
    if !has_read_access(&knowledge, &grants, &scope) {
        return Err(ServerError::Unauthorized(
            "You do not have permission to access this resource.".into(),
        ));
    }
    let write_access = has_write_access(&knowledge, &grants, &scope);
    Ok(Json(KnowledgeFilesResponse::new(
        &knowledge,
        grants,
        None,
        write_access,
    )))
}

/// `POST /api/v1/knowledge/create`.
pub async fn create_knowledge(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(form): Json<KnowledgeForm>,
) -> Result<Json<KnowledgeResponse>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    if !has_workspace_knowledge(&state, &user).await? {
        return Err(ServerError::Unauthorized(
            "You do not have permission to access this resource.".into(),
        ));
    }
    validate_meta(form.meta.as_ref())?;
    let meta = form.meta.as_ref().map(meta_value).transpose()?;
    let now = Utc::now();
    let record = KnowledgeRecord {
        id: Uuid::now_v7(),
        user_id: user.id,
        name: form.name,
        description: form.description,
        meta,
        created_at: now,
        updated_at: now,
    };
    let created = state.stores.knowledge.create_knowledge(record).await?;
    let inputs = parse_grant_inputs(form.access_grants.as_deref().unwrap_or_default());
    let grants = if inputs.is_empty() {
        Vec::new()
    } else {
        state
            .stores
            .access_grants
            .replace_grants("knowledge", created.id, inputs)
            .await?
    };
    Ok(Json(KnowledgeResponse {
        knowledge: KnowledgeBaseDto::new(&created, grants),
        files: None,
    }))
}

/// `POST /api/v1/knowledge/{id}/update` (POST, not PATCH).
pub async fn update_knowledge(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(form): Json<KnowledgeForm>,
) -> Result<Json<KnowledgeFilesResponse>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let Some(kid) = Uuid::parse_str(&id).ok() else {
        return Err(ServerError::InvalidRequest(
            "Knowledge base not found.".into(),
        ));
    };
    let knowledge = state
        .stores
        .knowledge
        .get_knowledge(kid)
        .await?
        .ok_or_else(|| ServerError::InvalidRequest("Knowledge base not found.".into()))?;
    let scope = scope_for(&state, &user).await?;
    let grants = grants_for(&state, kid).await?;
    if !has_write_access(&knowledge, &grants, &scope) {
        return Err(ServerError::InvalidRequest(
            "You do not have permission to access this resource.".into(),
        ));
    }
    validate_meta(form.meta.as_ref())?;
    let merged_meta = if let Some(patch) = &form.meta {
        if knowledge.user_id != user.id && !is_admin(&user) {
            return Err(ServerError::Forbidden(
                "You do not have permission to access this resource.".into(),
            ));
        }
        Some(merge_meta(knowledge.meta.as_ref(), patch))
    } else {
        None
    };
    let updated = state
        .stores
        .knowledge
        .update_knowledge(kid, &form.name, &form.description, merged_meta)
        .await?
        .ok_or_else(|| ServerError::InvalidRequest("Knowledge base not found.".into()))?;
    Ok(Json(KnowledgeFilesResponse::new(
        &updated,
        grants,
        Some(Vec::new()),
        false,
    )))
}

/// `POST /api/v1/knowledge/{id}/access/update`.
pub async fn update_access(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(form): Json<AccessGrantsForm>,
) -> Result<Json<KnowledgeFilesResponse>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let Some(kid) = Uuid::parse_str(&id).ok() else {
        return Err(ServerError::NotFound("Knowledge base not found.".into()));
    };
    let knowledge = state
        .stores
        .knowledge
        .get_knowledge(kid)
        .await?
        .ok_or_else(|| ServerError::NotFound("Knowledge base not found.".into()))?;
    let scope = scope_for(&state, &user).await?;
    let grants = grants_for(&state, kid).await?;
    if !has_write_access(&knowledge, &grants, &scope) {
        return Err(ServerError::InvalidRequest(
            "You do not have permission to access this resource.".into(),
        ));
    }
    let inputs = parse_grant_inputs(&form.access_grants);
    let saved = state
        .stores
        .access_grants
        .replace_grants("knowledge", kid, inputs)
        .await?;
    Ok(Json(KnowledgeFilesResponse::new(
        &knowledge,
        saved,
        Some(Vec::new()),
        false,
    )))
}

/// `DELETE /api/v1/knowledge/{id}/delete` — deletes KB, links, dirs, chunks, grants
/// and strips it from models' `meta.knowledge`.
pub async fn delete_knowledge(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<bool>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let Some(kid) = Uuid::parse_str(&id).ok() else {
        return Err(ServerError::InvalidRequest(
            "Knowledge base not found.".into(),
        ));
    };
    let knowledge = state
        .stores
        .knowledge
        .get_knowledge(kid)
        .await?
        .ok_or_else(|| ServerError::InvalidRequest("Knowledge base not found.".into()))?;
    let scope = scope_for(&state, &user).await?;
    let grants = grants_for(&state, kid).await?;
    if !has_write_access(&knowledge, &grants, &scope) {
        return Err(ServerError::InvalidRequest(
            "You do not have permission to access this resource.".into(),
        ));
    }
    strip_knowledge_from_models(&state, kid).await?;
    let _ = retrieval(&state).clear_knowledge(kid).await;
    let deleted = state.stores.knowledge.delete_knowledge(kid).await?;
    let _ = state
        .stores
        .access_grants
        .replace_grants("knowledge", kid, Vec::new())
        .await;
    Ok(Json(deleted))
}
