//! Session-search HTTP handlers (mounted by the integrator in `app_routes.rs`).
#![allow(missing_docs, clippy::missing_errors_doc)]

use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;

use super::service::SearchService;
use super::types::{SearchQuery, SearchResult};

fn service(state: &AppState) -> SearchService {
    SearchService::new(state.stores.search.clone()).with_workspaces(state.stores.workspaces.clone())
}

/// Session-search routes for the integrator to merge.
pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/search/sessions", post(search_sessions))
}

pub async fn search_sessions(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<SearchQuery>,
) -> Result<Json<SearchResult>, ServerError> {
    let result = service(&state).search(auth.user_id, body).await?;
    Ok(Json(result))
}
