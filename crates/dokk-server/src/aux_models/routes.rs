//! Aux-models HTTP handlers (mounted by the integrator in `app_routes.rs`).
#![allow(missing_docs, clippy::missing_errors_doc)]

use axum::extract::{Path, State};
use axum::routing::{get, put};
use axum::{Json, Router};

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;

use super::service::AuxModelService;
use super::types::{AuxModelRoute, AuxModelSelection, AuxModelTask};

fn service(state: &AppState) -> AuxModelService {
    AuxModelService::with_catalog(
        state.stores.aux_models.clone(),
        state.stores.configs.clone(),
        state.stores.models.clone(),
    )
}

/// `/api/v1/aux-models` routes for the integrator to merge.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/aux-models", get(list_aux_models))
        .route("/api/v1/aux-models/{task}", put(set_aux_model))
}

pub async fn list_aux_models(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<AuxModelRoute>>, ServerError> {
    let routes = service(&state).list(auth.user_id).await?;
    Ok(Json(routes))
}

pub async fn set_aux_model(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(task): Path<String>,
    Json(body): Json<AuxModelSelection>,
) -> Result<Json<AuxModelRoute>, ServerError> {
    let task = task
        .parse::<AuxModelTask>()
        .map_err(ServerError::InvalidRequest)?;
    let route = service(&state).set(auth.user_id, task, body).await?;
    Ok(Json(route))
}
