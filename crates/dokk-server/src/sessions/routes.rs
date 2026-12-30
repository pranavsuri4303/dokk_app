//! Session event-log HTTP handlers (mounted by the integrator in `app_routes.rs`).
#![allow(missing_docs, clippy::missing_errors_doc)]

use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;

use super::service::SessionEventsService;
use super::types::SessionEventsView;

#[derive(Debug, Deserialize)]
pub struct ListEventsQuery {
    pub after_seq: Option<i64>,
}

fn service(state: &AppState) -> SessionEventsService {
    SessionEventsService::new(
        state.stores.chats.clone(),
        state.stores.session_events.clone(),
    )
}

/// Session read routes for the integrator to merge.
pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/sessions/{id}/events", get(list_session_events))
}

/// `GET /api/v1/sessions/{id}/events?after_seq=` — durable event-log read path.
pub async fn list_session_events(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(query): Query<ListEventsQuery>,
) -> Result<Json<SessionEventsView>, ServerError> {
    Ok(Json(
        service(&state)
            .list(auth.user_id, id, query.after_seq)
            .await?,
    ))
}
