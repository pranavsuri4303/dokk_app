#![allow(missing_docs, clippy::missing_errors_doc, clippy::doc_markdown)]
//! Model routes: list available, get by id, create, update, delete, toggle.
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use chrono::Utc;
use serde::Deserialize;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::store::ModelRecord;

use super::types::{
    CreateModelRequest, ModelAccessResponse, ModelListEnvelope, ModelListItem, UpdateModelRequest,
};

#[derive(Debug, Deserialize)]
pub struct ModelGetQuery {
    pub id: String,
}

#[derive(Debug, Deserialize)]
pub struct ModelIdBody {
    pub id: String,
}

fn model_to_list_item(m: &ModelRecord) -> ModelListItem {
    let mut info = serde_json::Map::new();
    if let Some(bmid) = &m.base_model_id {
        info.insert("base_model_id".into(), bmid.clone().into());
    }
    ModelListItem {
        id: m.id.clone(),
        name: m.name.clone(),
        info: Some(serde_json::Value::Object(info)),
        owned_by: None,
    }
}

fn model_to_access(m: &ModelRecord, write_access: bool) -> ModelAccessResponse {
    ModelAccessResponse {
        id: m.id.clone(),
        user_id: m.user_id.map(|u| u.to_string()).unwrap_or_default(),
        base_model_id: m.base_model_id.clone(),
        name: m.name.clone(),
        meta: m.meta.clone(),
        params: m.params.clone(),
        is_active: m.is_active,
        updated_at: m.updated_at.timestamp(),
        created_at: m.created_at.timestamp(),
        write_access,
    }
}

pub async fn list_available_models(
    State(state): State<AppState>,
    _auth: AuthUser,
) -> Result<Json<ModelListEnvelope>, ServerError> {
    let models = state.stores.models.list_models().await?;
    let data: Vec<_> = models.iter().map(model_to_list_item).collect();
    Ok(Json(ModelListEnvelope { data }))
}

pub async fn get_model_by_id(
    State(state): State<AppState>,
    _auth: AuthUser,
    Query(q): Query<ModelGetQuery>,
) -> Result<Json<ModelAccessResponse>, ServerError> {
    let model = state
        .stores
        .models
        .get_model(&q.id)
        .await?
        .ok_or_else(|| ServerError::NotFound("model not found".into()))?;
    Ok(Json(model_to_access(&model, true)))
}

pub async fn create_model(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CreateModelRequest>,
) -> Result<impl IntoResponse, ServerError> {
    let now = Utc::now();
    let record = ModelRecord {
        id: body.id,
        user_id: Some(auth.user_id),
        base_model_id: body.base_model_id,
        name: body.name,
        meta: body.meta,
        params: body.params,
        is_active: body.is_active,
        created_at: now,
        updated_at: now,
    };
    let created = state.stores.models.create_model(record).await?;
    Ok((StatusCode::OK, Json(model_to_access(&created, true))))
}

pub async fn update_model(
    State(state): State<AppState>,
    _auth: AuthUser,
    Json(body): Json<UpdateModelRequest>,
) -> Result<impl IntoResponse, ServerError> {
    let model_id = body.id.clone();
    let existing = state
        .stores
        .models
        .get_model(&model_id)
        .await?
        .ok_or_else(|| ServerError::NotFound("model not found".into()))?;
    let updated = ModelRecord {
        id: existing.id.clone(),
        user_id: existing.user_id,
        base_model_id: body.base_model_id.or(existing.base_model_id),
        name: body.name.unwrap_or(existing.name),
        meta: body.meta.or(existing.meta),
        params: body.params.or(existing.params),
        is_active: body.is_active.unwrap_or(existing.is_active),
        created_at: existing.created_at,
        updated_at: Utc::now(),
    };
    let result = state
        .stores
        .models
        .update_model(&model_id, updated)
        .await?
        .ok_or_else(|| ServerError::NotFound("model not found".into()))?;
    Ok((StatusCode::OK, Json(model_to_access(&result, true))))
}

pub async fn delete_model(
    State(state): State<AppState>,
    _auth: AuthUser,
    Json(body): Json<ModelIdBody>,
) -> Result<Json<bool>, ServerError> {
    let ok = state.stores.models.delete_model(&body.id).await?;
    Ok(Json(ok))
}

pub async fn toggle_model(
    State(state): State<AppState>,
    _auth: AuthUser,
    Query(q): Query<ModelGetQuery>,
) -> Result<impl IntoResponse, ServerError> {
    let result = state
        .stores
        .models
        .toggle_model(&q.id)
        .await?
        .ok_or_else(|| ServerError::NotFound("model not found".into()))?;
    Ok((StatusCode::OK, Json(model_to_access(&result, true))))
}

// ── Stubs ─────────────────────────────────────────────────────────────

pub async fn stub_not_implemented() -> Result<(StatusCode, Json<serde_json::Value>), ServerError> {
    Ok((
        StatusCode::NOT_IMPLEMENTED,
        Json(
            serde_json::json!({"error": "Not implemented: this endpoint is reserved for a future lane."}),
        ),
    ))
}
