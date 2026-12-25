//! Content + blob routes for `/api/v1/files/{id}` and the upload processing
//! pipeline (formerly R6 stubs; the module keeps its frozen `mod.rs` name).
//! Raw bytes live in `files.blob`; extracted text lives in `files.meta.content`
//! (the knowledge retrieval seam, `knowledge/retrieval.rs:file_text`).

use std::fmt::Write as _;

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::response::{Json, Response};
use axum::routing::{get, post};
use axum::Router;
use serde_json::Value;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::files::extract::{PlainTextExtractor, TextExtractor};
use crate::files::routes::load_accessible;
use crate::files::types::{ContentForm, ContentQuery, ContentResponse};
use crate::store::files::meta_content;
use crate::store::{ContentStatus, FileRecord};

const NOT_FOUND: &str = "file not found";
const EMPTY_CONTENT: &str =
    "The content provided is empty. Please ensure that there is text or data present before proceeding.";

pub fn content_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/files/{id}/data/content", get(data_content))
        .route(
            "/api/v1/files/{id}/data/content/update",
            post(update_data_content),
        )
        .route("/api/v1/files/{id}/content", get(content))
        .route("/api/v1/files/{id}/content/html", get(content_html))
        .route("/api/v1/files/{id}/content/{file_name}", get(content_named))
}

fn not_found() -> ServerError {
    ServerError::NotFound(NOT_FOUND.into())
}

fn meta_str<'a>(record: &'a FileRecord, key: &str) -> Option<&'a str> {
    record
        .meta
        .as_ref()
        .and_then(|m| m.get(key))
        .and_then(Value::as_str)
}

fn display_name(record: &FileRecord) -> &str {
    meta_str(record, "name").unwrap_or(&record.filename)
}

/// RFC5987 percent-encoding (vendor `quote()` in Content-Disposition).
fn quote_filename(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn attachment(filename: &str, inline: bool) -> String {
    let kind = if inline { "inline" } else { "attachment" };
    format!("{kind}; filename*=UTF-8''{}", quote_filename(filename))
}

fn bytes_response(
    bytes: Vec<u8>,
    content_type: &str,
    disposition: Option<String>,
) -> Result<Response, ServerError> {
    let mut builder = Response::builder()
        .status(200)
        .header(CONTENT_TYPE, content_type);
    if let Some(disposition) = disposition {
        builder = builder.header(CONTENT_DISPOSITION, disposition);
    }
    builder
        .body(Body::from(bytes))
        .map_err(|e| ServerError::Internal(format!("response build: {e}")))
}

/// pending -> processing -> ready|error: extracts text from the stored blob
/// and persists it at `meta.content` so knowledge retrieval can index it.
pub(crate) async fn process_file(
    state: &AppState,
    record: FileRecord,
) -> Result<FileRecord, ServerError> {
    process_file_with(state, record, &PlainTextExtractor).await
}

pub(crate) async fn process_file_with(
    state: &AppState,
    record: FileRecord,
    extractor: &dyn TextExtractor,
) -> Result<FileRecord, ServerError> {
    let store = &state.stores.files;
    let _ = store
        .update_content_status(record.id, ContentStatus::Processing, None)
        .await?
        .ok_or_else(not_found)?;
    let content_type = meta_str(&record, "content_type");
    let blob = store.get_file_blob(record.id).await?.unwrap_or_default();
    match extractor.extract(&record.filename, content_type, &blob) {
        Ok(text) => {
            let _ = store
                .set_file_content(record.id, text.as_deref())
                .await?
                .ok_or_else(not_found)?;
            store
                .update_content_status(record.id, ContentStatus::Ready, None)
                .await?
                .ok_or_else(not_found)
        }
        Err(message) => {
            let _ = store.set_file_content(record.id, None).await?;
            store
                .update_content_status(record.id, ContentStatus::Error, Some(&message))
                .await?
                .ok_or_else(not_found)
        }
    }
}

/// `GET /api/v1/files/{id}/data/content` (`routers/files.py:834-852`).
pub async fn data_content(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ContentResponse>, ServerError> {
    let record = load_accessible(&state, &auth, id).await?;
    Ok(Json(ContentResponse {
        content: meta_content(record.meta.as_ref()).unwrap_or_default(),
    }))
}

/// `POST /api/v1/files/{id}/data/content/update` (`routers/files.py:862-944`);
/// KB re-indexing is left to the knowledge file/update route.
pub async fn update_data_content(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<ContentForm>,
) -> Result<Json<ContentResponse>, ServerError> {
    let _ = load_accessible(&state, &auth, id).await?;
    if body.content.trim().is_empty() {
        return Err(ServerError::InvalidRequest(EMPTY_CONTENT.into()));
    }
    state
        .stores
        .files
        .set_file_content(id, Some(&body.content))
        .await?
        .ok_or_else(not_found)?;
    Ok(Json(ContentResponse {
        content: body.content,
    }))
}

/// `GET /api/v1/files/{id}/content` (`routers/files.py:950-1013`) — serves the
/// stored blob with the vendor Content-Disposition rules.
pub async fn content(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(query): Query<ContentQuery>,
) -> Result<Response, ServerError> {
    let record = load_accessible(&state, &auth, id).await?;
    let blob = state
        .stores
        .files
        .get_file_blob(id)
        .await?
        .ok_or_else(|| ServerError::NotFound("Original file is unavailable.".into()))?;
    let filename = display_name(&record);
    let media = meta_str(&record, "content_type").unwrap_or("application/octet-stream");
    let is_pdf = media == "application/pdf" || filename.to_ascii_lowercase().ends_with(".pdf");
    let disposition = if query.attachment.unwrap_or(false) {
        Some(attachment(filename, false))
    } else if is_pdf {
        Some(attachment(filename, true))
    } else if media == "text/plain" {
        None
    } else {
        Some(attachment(filename, false))
    };
    let media_type = if is_pdf { "application/pdf" } else { media };
    bytes_response(blob, media_type, disposition)
}

/// `GET /api/v1/files/{id}/content/html` (`routers/files.py:1016-1062`) — the
/// file's owner must be an admin.
pub async fn content_html(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Response, ServerError> {
    let file = state
        .stores
        .files
        .get_file(id)
        .await?
        .ok_or_else(not_found)?;
    let owner_admin = state
        .stores
        .users
        .get_user(file.user_id)
        .await?
        .is_some_and(|u| u.role == "admin");
    if !owner_admin {
        return Err(not_found());
    }
    let _ = load_accessible(&state, &auth, id).await?;
    let blob = state
        .stores
        .files
        .get_file_blob(id)
        .await?
        .ok_or_else(not_found)?;
    let media = meta_str(&file, "content_type").unwrap_or("application/octet-stream");
    bytes_response(blob, media, None)
}

/// `GET /api/v1/files/{id}/content/{file_name}` (`routers/files.py:1065-1113`) —
/// attachment download; falls back to the extracted text as `.txt`.
pub async fn content_named(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, _file_name)): Path<(Uuid, String)>,
) -> Result<Response, ServerError> {
    let record = load_accessible(&state, &auth, id).await?;
    let disposition = Some(attachment(display_name(&record), false));
    if let Some(blob) = state.stores.files.get_file_blob(id).await? {
        let media = meta_str(&record, "content_type").unwrap_or("application/octet-stream");
        return bytes_response(blob, media, disposition);
    }
    let text = meta_content(record.meta.as_ref()).unwrap_or_default();
    bytes_response(text.into_bytes(), "text/plain", disposition)
}
