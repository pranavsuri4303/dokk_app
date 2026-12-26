//! Config routes: route table, auth guards, KV endpoints, R6 stubs. Section
//! form handlers live in [`super::sections`]; `GET /api/config` in
//! [`super::app_config`].
use axum::extract::{OriginalUri, Path, State};
use axum::http::StatusCode;
use axum::response::Json;
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Map, Value};

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::configs::app_config::app_config;
use crate::configs::sections;
use crate::configs::types::{ImportConfigForm, InterfaceVisibilityForm};
use crate::error::ServerError;
use crate::store::ConfigRecord;

/// All configs-domain routes (including `/api/config`). Merge into the app
/// router before `with_state`; deferred vendor routes answer 501.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/config", get(app_config))
        .route("/api/v1/configs/export", get(export_config))
        .route("/api/v1/configs/import", post(import_config))
        .route("/api/v1/configs/namespace/{namespace}", get(get_namespace))
        .route(
            "/api/v1/configs/interface/visibility",
            post(set_interface_visibility),
        )
        .route(
            "/api/v1/configs/connections",
            get(sections::get_connections).post(sections::set_connections),
        )
        .route(
            "/api/v1/configs/code_execution",
            get(sections::get_code_execution).post(sections::set_code_execution),
        )
        .route(
            "/api/v1/configs/models",
            get(sections::get_models).post(sections::set_models),
        )
        .route(
            "/api/v1/configs/models/defaults",
            get(sections::get_models_defaults),
        )
        .route(
            "/api/v1/configs/subagents",
            get(sections::get_subagents).post(sections::set_subagents),
        )
        .route(
            "/api/v1/configs/suggestions",
            post(sections::set_suggestions),
        )
        .route(
            "/api/v1/configs/banners",
            get(sections::get_banners).post(sections::set_banners),
        )
        // Deferred vendor routes (R6): outbound probes, OAuth client
        // registration, tool-server/machines domain, router-model validation.
        .route(
            "/api/v1/configs/router_models",
            get(not_implemented).post(not_implemented),
        )
        .route("/api/v1/configs/connections/catalog", get(not_implemented))
        .route("/api/v1/configs/connectors/catalog", get(not_implemented))
        .route("/api/v1/configs/connectors/auth", post(not_implemented))
        .route(
            "/api/v1/configs/oauth/clients/register",
            post(not_implemented),
        )
        .route(
            "/api/v1/configs/connectors",
            get(not_implemented).post(not_implemented),
        )
        .route(
            "/api/v1/configs/tool_servers",
            get(not_implemented).post(not_implemented),
        )
        .route(
            "/api/v1/configs/machines",
            get(not_implemented).post(not_implemented),
        )
        .route("/api/v1/configs/machines/verify", post(not_implemented))
        .route("/api/v1/configs/connectors/verify", post(not_implemented))
        .route("/api/v1/configs/tool_servers/verify", post(not_implemented))
}

async fn not_implemented(
    _auth: AuthUser,
    OriginalUri(uri): OriginalUri,
) -> (StatusCode, Json<Value>) {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(json!({
            "error": format!(
                "NotImplemented: {} is deferred (outbound probe / OAuth registration / tool-server+machines domain / router-model validation)",
                uri.path()
            )
        })),
    )
}

// ── auth guards: Dokk normalizes vendor's 401-for-non-admin to 403 ───────

pub(crate) async fn require_admin(state: &AppState, auth: &AuthUser) -> Result<(), ServerError> {
    let user = state
        .stores
        .users
        .get_user(auth.user_id)
        .await?
        .ok_or_else(|| ServerError::Unauthorized("Invalid token.".into()))?;
    if user.role != "admin" {
        return Err(ServerError::Forbidden("Admin access required.".into()));
    }
    Ok(())
}

pub(crate) async fn require_verified(state: &AppState, auth: &AuthUser) -> Result<(), ServerError> {
    let user = state
        .stores
        .users
        .get_user(auth.user_id)
        .await?
        .ok_or_else(|| ServerError::Unauthorized("Invalid token.".into()))?;
    if user.role != "admin" && user.role != "user" {
        return Err(ServerError::Forbidden("Verified user required.".into()));
    }
    Ok(())
}

// ── KV endpoints ─────────────────────────────────────────────────────────

fn to_map(rows: Vec<ConfigRecord>) -> Map<String, Value> {
    rows.into_iter().map(|r| (r.key, r.value)).collect()
}

pub async fn export_config(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Map<String, Value>>, ServerError> {
    require_admin(&state, &auth).await?;
    Ok(Json(to_map(state.stores.configs.get_all().await?)))
}

pub async fn import_config(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<ImportConfigForm>,
) -> Result<Json<Map<String, Value>>, ServerError> {
    require_admin(&state, &auth).await?;
    if let Some(params) = body.config.get("models.default_params") {
        crate::configs::sections::check_function_calling(params.get("function_calling"))?;
    }
    state
        .stores
        .configs
        .upsert(body.config.into_iter().collect())
        .await?;
    Ok(Json(to_map(state.stores.configs.get_all().await?)))
}

pub async fn get_namespace(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(namespace): Path<String>,
) -> Result<Json<Map<String, Value>>, ServerError> {
    require_admin(&state, &auth).await?;
    Ok(Json(to_map(
        state.stores.configs.get_namespace(&namespace).await?,
    )))
}

pub async fn set_interface_visibility(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<InterfaceVisibilityForm>,
) -> Result<Json<InterfaceVisibilityForm>, ServerError> {
    require_admin(&state, &auth).await?;
    let value = body.visibility_value();
    state
        .stores
        .configs
        .upsert(vec![("ui.visibility".to_string(), value)])
        .await?;
    Ok(Json(body))
}
