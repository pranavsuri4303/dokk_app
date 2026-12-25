//! `/api/v1/files` handlers — contract slice `docs/api/domains/files.json`.

use std::convert::Infallible;
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::HeaderMap;
use axum::response::sse::{Event, Sse};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{delete, get, post};
use axum::Router;
use chrono::Utc;
use futures::stream::{self, Stream};
use serde_json::Value;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::files::types::{
    FileDetailResponse, FileListResponse, FileResponse, ListQuery, MessageResponse,
    ProcessStatusQuery, ProcessStatusResponse, RenameRequest, SearchQuery, UploadQuery,
    UploadResponse, UserSearchQuery,
};
use crate::files::{extract, stubs};
use crate::store::{ContentStatus, FileRecord};

const PAGE_SIZE: i64 = 50;
const MAX_UPLOAD_BYTES: usize = 50 * 1024 * 1024;
const MAX_STREAM_POLLS: u32 = 7200;
const NOT_FOUND: &str = "file not found";

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/files/", post(upload_file).get(list_files))
        .route("/api/v1/files", post(upload_file).get(list_files))
        .route("/api/v1/files/search", get(search_files))
        .route("/api/v1/files/user/search", get(search_user_files))
        .route("/api/v1/files/count", get(count_files))
        .route("/api/v1/files/user/count", get(count_user_files))
        .route("/api/v1/files/all", delete(delete_all_files))
        .route("/api/v1/files/{id}", get(get_file).delete(delete_file))
        .route("/api/v1/files/{id}/process/status", get(get_process_status))
        .route("/api/v1/files/{id}/rename", post(rename_file))
        // R6 NotImplemented stubs (content + extraction are Wave D / storage).
        .route("/api/v1/files/{id}/data/content", get(stubs::data_content))
        .route(
            "/api/v1/files/{id}/data/content/update",
            post(stubs::update_data_content),
        )
        .route("/api/v1/files/{id}/content", get(stubs::content))
        .route("/api/v1/files/{id}/content/html", get(stubs::content_html))
        .route(
            "/api/v1/files/{id}/content/{file_name}",
            get(stubs::content_named),
        )
        .layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES))
}

async fn is_admin(state: &AppState, user_id: Uuid) -> Result<bool, ServerError> {
    let user = state.stores.users.get_user(user_id).await?;
    Ok(user.is_some_and(|u| u.role == "admin"))
}

/// Admin with `BYPASS_ADMIN_ACCESS_CONTROL` sees every user's files
/// (`routers/files.py:649`); everyone else is scoped to their own.
async fn scope_user(state: &AppState, auth: &AuthUser) -> Result<Option<Uuid>, ServerError> {
    if is_admin(state, auth.user_id).await? {
        Ok(None)
    } else {
        Ok(Some(auth.user_id))
    }
}

/// Owner or admin may read/write a file (vendor `:756`, `:1177`;
/// `access_grants` grants deferred). Unknown and foreign ids both answer 404.
async fn load_accessible(
    state: &AppState,
    auth: &AuthUser,
    id: Uuid,
) -> Result<FileRecord, ServerError> {
    let file = state
        .stores
        .files
        .get_file(id)
        .await?
        .ok_or_else(|| ServerError::NotFound(NOT_FOUND.into()))?;
    if file.user_id != auth.user_id && !is_admin(state, auth.user_id).await? {
        return Err(ServerError::NotFound(NOT_FOUND.into()));
    }
    Ok(file)
}

fn page_bounds(
    skip: Option<i64>,
    skip_default: i64,
    limit: Option<i64>,
    limit_default: i64,
) -> Result<(i64, i64), ServerError> {
    let skip = skip.unwrap_or(skip_default);
    let limit = limit.unwrap_or(limit_default);
    if skip < 0 {
        return Err(ServerError::InvalidRequest("skip must be >= 0".into()));
    }
    if !(1..=1000).contains(&limit) {
        return Err(ServerError::InvalidRequest("limit must be 1..=1000".into()));
    }
    Ok((skip, limit))
}

/// pending -> processing -> ready. Text extraction/indexing belongs to the
/// knowledge domain (Wave D); upload processing is metadata-only for now.
async fn process_file(state: &AppState, record: FileRecord) -> Result<FileRecord, ServerError> {
    let store = &state.stores.files;
    let _ = store
        .update_content_status(record.id, ContentStatus::Processing, None)
        .await?
        .ok_or_else(|| ServerError::NotFound(NOT_FOUND.into()))?;
    store
        .update_content_status(record.id, ContentStatus::Ready, None)
        .await?
        .ok_or_else(|| ServerError::NotFound(NOT_FOUND.into()))
}

/// `POST /api/v1/files/` — multipart upload with hash dedup.
pub async fn upload_file(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<UploadQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<UploadResponse>, ServerError> {
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let form = extract::parse_multipart(content_type, &body)?;
    let filename = extract::basename(&form.filename)
        .ok_or_else(|| ServerError::InvalidRequest("filename required".into()))?;
    let metadata = extract::parse_metadata(form.metadata.as_deref())?;
    let hash = metadata
        .get("file_hash")
        .and_then(Value::as_str)
        .filter(|h| !h.is_empty())
        .map_or_else(|| extract::sha256_hex_bytes(&form.content), str::to_string);
    let process = query.process.unwrap_or(true);

    if let Some(mut existing) = state
        .stores
        .files
        .find_file_by_hash(auth.user_id, &hash)
        .await?
    {
        if process && existing.content_status == ContentStatus::Pending {
            existing = process_file(&state, existing).await?;
        }
        return Ok(Json(UploadResponse {
            file: FileResponse::from_record(&existing, true),
            status: process.then_some(true),
        }));
    }

    let now = Utc::now();
    let meta = serde_json::json!({
        "name": filename.as_str(),
        "content_type": form.content_type,
        "size": form.content.len(),
        "file_hash": hash.as_str(),
        "data": metadata,
    });
    let record = FileRecord {
        id: Uuid::now_v7(),
        user_id: auth.user_id,
        hash: Some(hash),
        filename: filename.clone(),
        path: None,
        content_status: ContentStatus::Pending,
        meta: Some(meta),
        created_at: now,
        updated_at: now,
    };
    let mut record = state.stores.files.create_file(record).await?;
    if process {
        record = process_file(&state, record).await?;
    }
    Ok(Json(UploadResponse {
        file: FileResponse::from_record(&record, true),
        status: process.then_some(true),
    }))
}

/// `GET /api/v1/files/` — 50-per-page list, `updated_at` DESC.
pub async fn list_files(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<ListQuery>,
) -> Result<Json<FileListResponse>, ServerError> {
    let page = query.page.unwrap_or(1);
    if page < 1 {
        return Err(ServerError::InvalidRequest("page must be >= 1".into()));
    }
    let content = query.content.unwrap_or(true);
    let scope = scope_user(&state, &auth).await?;
    let skip = (page - 1).saturating_mul(PAGE_SIZE);
    let items = state
        .stores
        .files
        .list_files(scope, skip, PAGE_SIZE)
        .await?;
    let total = state.stores.files.count_files(scope).await?;
    Ok(Json(FileListResponse {
        items: items
            .iter()
            .map(|r| FileResponse::from_record(r, content))
            .collect(),
        total,
    }))
}

/// `GET /api/v1/files/search` — 404 when nothing matches (`routers/files.py:675-679`).
pub async fn search_files(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Vec<FileResponse>>, ServerError> {
    let (skip, limit) = page_bounds(query.skip, 0, query.limit, 100)?;
    let content = query.content.unwrap_or(true);
    let scope = scope_user(&state, &auth).await?;
    let hits = state
        .stores
        .files
        .search_files(scope, &query.filename, skip, limit)
        .await?;
    if hits.is_empty() {
        return Err(ServerError::NotFound(
            "No files found matching the pattern.".into(),
        ));
    }
    Ok(Json(
        hits.iter()
            .map(|r| FileResponse::from_record(r, content))
            .collect(),
    ))
}

/// `GET /api/v1/files/user/search` — caller-scoped, empty array is not an error.
pub async fn search_user_files(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<UserSearchQuery>,
) -> Result<Json<Vec<FileResponse>>, ServerError> {
    let (skip, limit) = page_bounds(query.skip, 0, query.limit, 50)?;
    let pattern = query.filename.as_deref().unwrap_or("*");
    let content = query.content.unwrap_or(false);
    let hits = state
        .stores
        .files
        .search_files(Some(auth.user_id), pattern, skip, limit)
        .await?;
    Ok(Json(
        hits.iter()
            .map(|r| FileResponse::from_record(r, content))
            .collect(),
    ))
}

pub async fn count_files(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<i64>, ServerError> {
    let scope = scope_user(&state, &auth).await?;
    Ok(Json(state.stores.files.count_files(scope).await?))
}

pub async fn count_user_files(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<i64>, ServerError> {
    Ok(Json(
        state.stores.files.count_files(Some(auth.user_id)).await?,
    ))
}

/// `DELETE /api/v1/files/all` — admin only. Dokk answers 403 (vendor
/// `get_admin_user` raises 401; P6 normalization, see the slice).
pub async fn delete_all_files(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<MessageResponse>, ServerError> {
    if !is_admin(&state, auth.user_id).await? {
        return Err(ServerError::Forbidden("admin role required".into()));
    }
    state.stores.files.delete_all_files().await?;
    Ok(Json(MessageResponse {
        message: "All files deleted successfully",
    }))
}

pub async fn get_file(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<FileDetailResponse>, ServerError> {
    let record = load_accessible(&state, &auth, id).await?;
    Ok(Json(FileDetailResponse {
        file: FileResponse::from_record(&record, true),
        path: record.path.clone(),
        // Extracted content is empty until Wave D, so is_full_text is false.
        full_text: false,
    }))
}

pub async fn delete_file(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<MessageResponse>, ServerError> {
    let _ = load_accessible(&state, &auth, id).await?;
    if !state.stores.files.delete_file(id).await? {
        return Err(ServerError::NotFound(NOT_FOUND.into()));
    }
    Ok(Json(MessageResponse {
        message: "File deleted successfully",
    }))
}

pub async fn rename_file(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<RenameRequest>,
) -> Result<Json<FileResponse>, ServerError> {
    if body.filename.trim().is_empty() {
        return Err(ServerError::InvalidRequest("filename required".into()));
    }
    let _ = load_accessible(&state, &auth, id).await?;
    let updated = state
        .stores
        .files
        .rename_file(id, &body.filename)
        .await?
        .ok_or_else(|| ServerError::NotFound(NOT_FOUND.into()))?;
    Ok(Json(FileResponse::from_record(&updated, true)))
}

/// `GET /api/v1/files/{id}/process/status` — JSON poll or SSE stream.
pub async fn get_process_status(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(query): Query<ProcessStatusQuery>,
) -> Result<Response, ServerError> {
    let record = load_accessible(&state, &auth, id).await?;
    if query.stream.unwrap_or(false) {
        return Ok(sse_status_stream(&state, id).into_response());
    }
    Ok(Json(ProcessStatusResponse::from_record(&record)).into_response())
}

/// SSE frame stream parity with `routers/files.py:789-815`: one `data: {json}`
/// event per poll, stopping on `completed|failed` or `not_found`.
fn sse_status_stream(
    state: &AppState,
    id: Uuid,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let store = state.stores.files.clone();
    let stream = stream::unfold((store, id, 0u32), |(store, id, polls)| async move {
        if polls >= MAX_STREAM_POLLS {
            return None;
        }
        let (payload, done) = match store.get_file(id).await {
            Ok(Some(record)) => {
                let body = ProcessStatusResponse::from_record(&record);
                (
                    serde_json::to_string(&body).unwrap_or_default(),
                    record.content_status.is_terminal(),
                )
            }
            Ok(None) => ("{\"status\":\"not_found\"}".to_string(), true),
            Err(_) => ("{\"status\":\"failed\"}".to_string(), true),
        };
        if !done {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        Some((Ok(Event::default().data(payload)), (store, id, polls + 1)))
    });
    Sse::new(stream)
}
