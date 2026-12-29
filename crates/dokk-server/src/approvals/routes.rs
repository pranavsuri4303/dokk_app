//! Approvals HTTP handlers (mounted by the integrator in `app_routes.rs`).
#![allow(missing_docs, clippy::missing_errors_doc)]

use axum::extract::{Path, State};
use axum::Json;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;

use super::service::ApprovalService;
use super::types::{view, ApprovalView, DecideApprovalRequest};

fn service(state: &AppState) -> ApprovalService {
    ApprovalService::new(
        state.stores.approvals.clone(),
        state.stores.realtime.clone(),
    )
}

pub async fn list_pending(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<ApprovalView>>, ServerError> {
    let records = service(&state).list_pending(auth.user_id).await?;
    Ok(Json(records.iter().map(view).collect()))
}

pub async fn decide_approval(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<DecideApprovalRequest>,
) -> Result<Json<ApprovalView>, ServerError> {
    let record = service(&state)
        .decide(id, &body.outcome, auth.user_id)
        .await?;
    Ok(Json(view(&record)))
}

pub async fn cancel_approval(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ApprovalView>, ServerError> {
    let record = service(&state).cancel(id, auth.user_id).await?;
    Ok(Json(view(&record)))
}
