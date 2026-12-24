use axum::extract::{Path, State};
use axum::response::Json;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::pins::types::{CreatePinRequest, DeletePinPath, PinResponse};

const VALID_RESOURCE_TYPES: &[&str] = &["folder", "note", "canvas", "artifact"];

fn validate_resource_type(rt: &str) -> Result<(), ServerError> {
    if VALID_RESOURCE_TYPES.contains(&rt) {
        Ok(())
    } else {
        Err(ServerError::InvalidRequest(format!(
            "invalid resource_type: {rt}"
        )))
    }
}

pub async fn list_pins(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<PinResponse>>, ServerError> {
    let pins = state.stores.pins.list_pins(auth.user_id, None).await?;
    Ok(Json(pins.into_iter().map(Into::into).collect()))
}

pub async fn create_pin(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CreatePinRequest>,
) -> Result<Json<bool>, ServerError> {
    validate_resource_type(&body.resource_type)?;
    state
        .stores
        .pins
        .create_pin(auth.user_id, &body.resource_type, body.resource_id)
        .await?;
    Ok(Json(true))
}

pub async fn delete_pin(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(path): Path<DeletePinPath>,
) -> Result<Json<bool>, ServerError> {
    validate_resource_type(&path.resource_type)?;
    let _ = state
        .stores
        .pins
        .delete_pin(auth.user_id, &path.resource_type, path.resource_id)
        .await?;
    Ok(Json(true))
}
