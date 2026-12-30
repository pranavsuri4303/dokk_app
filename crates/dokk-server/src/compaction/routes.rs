//! Compaction HTTP handlers (mounted by the integrator in `app_routes.rs`).
#![allow(missing_docs, clippy::missing_errors_doc)]

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::aux_models::service::AuxModelService;
use crate::error::ServerError;

use super::service::CompactionService;
use super::summarizer::Summarizer;
use super::types::{
    status_view, CompactionRequest, CompactionStatus, STATUS_IDLE, STATUS_SUCCEEDED,
};

fn service(state: &AppState) -> CompactionService {
    CompactionService::new(
        state.stores.compactions.clone(),
        state.stores.messages.clone(),
        state.stores.chats.clone(),
        summarizer(state),
    )
}

fn summarizer(state: &AppState) -> Summarizer {
    Summarizer::new(
        state.stores.models.clone(),
        AuxModelService::with_catalog(
            state.stores.aux_models.clone(),
            state.stores.configs.clone(),
            state.stores.models.clone(),
        ),
        state.openai_provider.clone(),
        state.ollama_provider.clone(),
    )
}

/// Compaction routes for the integrator to merge.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/sessions/{id}/compact", post(compact_now))
        .route("/api/v1/sessions/{id}/compaction", get(get_compaction))
}

/// POST /api/v1/sessions/{id}/compact — manual compaction (synchronous first
/// cut). The optional body (`range` / `retain_tail`) is accepted for wire
/// shape but ignored until range selection lands in a later lane.
pub async fn compact_now(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(session_id): Path<Uuid>,
    _body: Option<Json<CompactionRequest>>,
) -> Result<(StatusCode, Json<CompactionStatus>), ServerError> {
    let record = service(&state)
        .compact_now(auth.user_id, session_id)
        .await?;
    let status = status_view(STATUS_SUCCEEDED, Some(&record));
    Ok((StatusCode::ACCEPTED, Json(status)))
}

/// GET /api/v1/sessions/{id}/compaction — last committed summary + status.
pub async fn get_compaction(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(session_id): Path<Uuid>,
) -> Result<Json<CompactionStatus>, ServerError> {
    let last = service(&state)
        .last_summary(auth.user_id, session_id)
        .await?;
    let status = match &last {
        Some(_) => STATUS_SUCCEEDED,
        None => STATUS_IDLE,
    };
    Ok(Json(status_view(status, last.as_ref())))
}
