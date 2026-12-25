#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use axum::extract::{Path, State};
use axum::response::Json;
use axum::routing::post;
use axum::Router;
use chrono::Utc;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::knowledge::access::{
    check_upload_limits, config_i64, grants_for, is_admin, retrieval, scope_for, verified_user,
    verify_directory,
};
use crate::knowledge::routes_files::load_writable_kb;
use crate::knowledge::types::{
    FileMetadataResponse, KnowledgeFileIdForm, KnowledgeFilesResponse, ValidateUploadForm,
};
use crate::store::knowledge::{has_write_access, KnowledgeFileLink, KnowledgeRecord};
use crate::store::UserRecord;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/knowledge/{id}/files/batch/add",
            post(batch_add_files),
        )
        .route(
            "/api/v1/knowledge/{id}/files/validate",
            post(validate_upload),
        )
}

pub(crate) async fn load_write_strict(
    state: &AppState,
    user: &UserRecord,
    id: &str,
) -> Result<(Uuid, KnowledgeRecord), ServerError> {
    let Some(kid) = Uuid::parse_str(id).ok() else {
        return Err(ServerError::NotFound("Knowledge base not found.".into()));
    };
    let knowledge = state
        .stores
        .knowledge
        .get_knowledge(kid)
        .await?
        .ok_or_else(|| ServerError::NotFound("Knowledge base not found.".into()))?;
    let scope = scope_for(state, user).await?;
    let grants = grants_for(state, kid).await?;
    if !has_write_access(&knowledge, &grants, &scope) {
        return Err(ServerError::Forbidden(
            "You do not have permission to access this resource.".into(),
        ));
    }
    Ok((kid, knowledge))
}

/// `POST /api/v1/knowledge/{id}/files/batch/add` — body is a bare array.
#[allow(clippy::too_many_lines)]
pub async fn batch_add_files(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(forms): Json<Vec<KnowledgeFileIdForm>>,
) -> Result<Json<KnowledgeFilesResponse>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let (kid, knowledge, grants) = load_writable_kb(&state, &user, &id).await?;
    if let Some(limit) = config_i64(&state, "knowledge.max_upload_count").await? {
        if i64::try_from(forms.len()).unwrap_or(i64::MAX) > limit {
            return Err(ServerError::InvalidRequest(format!(
                "You can only upload a maximum of {limit} file(s) per batch."
            )));
        }
    }
    let mut parsed = Vec::with_capacity(forms.len());
    for form in &forms {
        let directory_id = verify_directory(&state, kid, form.directory_id.as_deref()).await?;
        let file_id = Uuid::parse_str(&form.file_id)
            .map_err(|_| ServerError::InvalidRequest(format!("File {} not found", form.file_id)))?;
        let file = state.stores.files.get_file(file_id).await?.ok_or_else(|| {
            ServerError::InvalidRequest(format!("File {} not found", form.file_id))
        })?;
        if file.user_id != user.id && !is_admin(&user) {
            return Err(ServerError::Forbidden(
                "You do not have permission to access this resource.".into(),
            ));
        }
        parsed.push((file, directory_id));
    }
    let mut new_entries = Vec::new();
    for (file, directory_id) in parsed {
        if state
            .stores
            .knowledge
            .get_file_link(kid, file.id)
            .await?
            .is_none()
        {
            new_entries.push((file, directory_id));
        }
    }
    if new_entries.is_empty() {
        return Ok(Json(KnowledgeFilesResponse::new(
            &knowledge,
            grants,
            Some(Vec::new()),
            false,
        )));
    }
    let max_size = new_entries
        .iter()
        .filter_map(|(f, _)| {
            f.meta
                .as_ref()
                .and_then(|m| m.get("size"))
                .and_then(Value::as_i64)
        })
        .max();
    let exclude: Vec<Uuid> = new_entries.iter().map(|(f, _)| f.id).collect();
    check_upload_limits(
        &state,
        &knowledge,
        i64::try_from(new_entries.len()).unwrap_or(i64::MAX),
        max_size,
        &exclude,
        true,
    )
    .await?;

    let mut reserved: Vec<Uuid> = Vec::new();
    for (file, directory_id) in &new_entries {
        let now = Utc::now();
        let link = KnowledgeFileLink {
            id: Uuid::now_v7(),
            knowledge_id: kid,
            file_id: file.id,
            directory_id: *directory_id,
            user_id: user.id,
            created_at: now,
            updated_at: now,
        };
        if state.stores.knowledge.add_file_link(link).await?.is_none() {
            for r in &reserved {
                let _ = state.stores.knowledge.remove_file_link(kid, *r).await;
            }
            return Err(ServerError::InvalidRequest(format!(
                "Failed to link file {} to knowledge {kid}",
                file.id
            )));
        }
        reserved.push(file.id);
    }
    let service = retrieval(&state);
    let mut successful: Vec<Uuid> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    for (file, _) in &new_entries {
        match service.index_file(kid, file).await {
            Ok(_) => successful.push(file.id),
            Err(e) => {
                let _ = state.stores.knowledge.remove_file_link(kid, file.id).await;
                let _ = service.remove_file(kid, file.id).await;
                errors.push(format!("{}: {e}", file.id));
            }
        }
    }
    let metas: Vec<FileMetadataResponse> = new_entries
        .iter()
        .filter(|(f, _)| successful.contains(&f.id))
        .map(|(f, _)| FileMetadataResponse::from(f))
        .collect();
    let mut response = KnowledgeFilesResponse::new(&knowledge, grants, Some(metas), false);
    if !errors.is_empty() {
        response.warnings = Some(json!({
            "message": "Some files failed to process",
            "errors": errors,
        }));
    }
    Ok(Json(response))
}

/// `POST /api/v1/knowledge/{id}/files/validate` — preflight capacity check.
pub async fn validate_upload(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(form): Json<ValidateUploadForm>,
) -> Result<Json<Value>, ServerError> {
    let user = verified_user(&state, &auth).await?;
    let (kid, knowledge) = load_write_strict(&state, &user, &id).await?;
    let removed: Vec<Uuid> = form
        .removed_file_ids
        .iter()
        .filter_map(|s| Uuid::parse_str(s).ok())
        .collect();
    check_upload_limits(
        &state,
        &knowledge,
        form.count,
        form.file_size,
        &removed,
        true,
    )
    .await?;
    let _ = kid;
    Ok(Json(json!({"status": true})))
}
