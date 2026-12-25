//! `GET /api/config` — public app projection. Reads an allowlist of config
//! keys only; secret-shaped keys (oauth clients, provider configs, tool-server
//! / machine connections) are never projected.
use axum::extract::State;
use axum::http::header::AUTHORIZATION;
use axum::http::HeaderMap;
use axum::response::Json;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::atomic::Ordering;

use crate::app::AppState;
use crate::auth::middleware::{authenticate_token, cookie_token};
use crate::configs::types::{
    bool_or, str_or, val_or, AppConfigResponse, CodeConfig, FeaturesConfig, FileConfig,
    ImageCompressionConfig, OAuthPublicConfig, UiConfig,
};
use crate::error::ServerError;
use crate::store::UserRecord;

const APP_CONFIG_KEYS: &[&str] = &[
    "ui.default_locale",
    "ui.i18n",
    "oauth.auto_redirect",
    "ldap.enable",
    "ui.enable_login_form",
    "ui.default_models",
    "ui.default_pinned_models",
    "ui.prompt_suggestions",
    "ui.prompt_suggestions_i18n",
    "code_execution.engine",
    "code_interpreter.engine",
    "rag.file.max_size",
    "rag.file.max_count",
    "rag.full_context",
    "rag.bypass_embedding_and_retrieval",
    "rag.full_context_char_threshold",
    "rag.full_text_threshold_type",
    "file.image_compression_width",
    "file.image_compression_height",
    "user.permissions",
    "ui.default_interface_settings",
    "ui.visibility",
    "ui.pending_user_overlay_title",
    "ui.pending_user_overlay_content",
    "ui.watermark",
    "auth.enable_api_keys",
    "ui.enable_password_change_form",
    "folders.enable",
    "folders.max_file_count",
    "subagents.enable",
];

async fn optional_user(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<Option<UserRecord>, ServerError> {
    let header_token = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(|h| h.strip_prefix("Bearer ").unwrap_or("").to_string());
    let token = header_token.or_else(|| cookie_token(headers));
    let Some(token) = token else {
        return Ok(None);
    };
    let invalid = || ServerError::Unauthorized("Invalid token.".into());
    let auth = authenticate_token(state, &token)
        .await
        .map_err(|_| invalid())?;
    let user = state
        .stores
        .users
        .get_user(auth.user_id)
        .await?
        .ok_or_else(invalid)?;
    Ok(Some(user))
}

async fn read_app_rows(state: &AppState) -> Result<HashMap<&'static str, Value>, ServerError> {
    let rows = state.stores.configs.get_many(APP_CONFIG_KEYS).await?;
    let mut out = HashMap::new();
    for key in APP_CONFIG_KEYS {
        if let Some(row) = rows.iter().find(|r| r.key == *key) {
            out.insert(*key, row.value.clone());
        }
    }
    Ok(out)
}

pub async fn app_config(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AppConfigResponse>, ServerError> {
    let user = optional_user(&state, &headers).await?;
    let rows = read_app_rows(&state).await?;
    let enable_signup = state
        .stores
        .configs
        .get_signup_enabled()
        .await?
        .unwrap_or_else(|| state.signup_enabled.load(Ordering::SeqCst));
    let onboarding = if user.is_none() && state.stores.users.count_users().await? == 0 {
        Some(true)
    } else {
        None
    };
    let mut resp = AppConfigResponse {
        onboarding,
        status: true,
        name: "Dokk".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        default_locale: str_or(&rows, "ui.default_locale", ""),
        i18n: val_or(&rows, "ui.i18n", json!({})),
        oauth: OAuthPublicConfig {
            providers: Map::new(),
            auto_redirect: val_or(&rows, "oauth.auto_redirect", Value::Null),
        },
        features: base_features(&rows, enable_signup),
        default_models: None,
        fallback_default_models: None,
        default_pinned_models: None,
        default_prompt_suggestions: None,
        default_prompt_suggestions_i18n: None,
        user_count: None,
        code: None,
        file: None,
        permissions: None,
        ui: None,
    };
    match user.as_ref().map(|u| u.role.as_str()) {
        Some("admin" | "user") => apply_verified(&mut resp, &state, &rows).await?,
        Some("pending") => apply_pending(&mut resp, &rows),
        _ => {}
    }
    Ok(Json(resp))
}

fn base_features(rows: &HashMap<&'static str, Value>, enable_signup: bool) -> FeaturesConfig {
    FeaturesConfig {
        slim: false,
        auth_sessions: true,
        browser_session_idle_timeout: -1,
        tether: false,
        auth: true,
        auth_trusted_header: false,
        enable_signup_password_confirmation: false,
        enable_ldap: bool_or(rows, "ldap.enable", false),
        enable_signup,
        enable_login_form: bool_or(rows, "ui.enable_login_form", true),
        enable_websocket: true,
        enable_api_keys: None,
        enable_password_change_form: None,
        enable_folders: None,
        folder_max_file_count: None,
        enable_subagents: None,
    }
}

async fn apply_verified(
    resp: &mut AppConfigResponse,
    state: &AppState,
    rows: &HashMap<&'static str, Value>,
) -> Result<(), ServerError> {
    resp.features.enable_api_keys = Some(bool_or(rows, "auth.enable_api_keys", false));
    resp.features.enable_password_change_form =
        Some(bool_or(rows, "ui.enable_password_change_form", true));
    resp.features.enable_folders = Some(bool_or(rows, "folders.enable", true));
    resp.features.folder_max_file_count = Some(val_or(rows, "folders.max_file_count", Value::Null));
    resp.features.enable_subagents = Some(bool_or(rows, "subagents.enable", false));
    resp.default_models = Some(val_or(rows, "ui.default_models", Value::Null));
    resp.fallback_default_models = Some(val_or(rows, "ui.default_models", Value::Null));
    resp.default_pinned_models = Some(val_or(rows, "ui.default_pinned_models", Value::Null));
    resp.default_prompt_suggestions = Some(val_or(rows, "ui.prompt_suggestions", Value::Null));
    resp.default_prompt_suggestions_i18n =
        Some(val_or(rows, "ui.prompt_suggestions_i18n", json!({})));
    resp.user_count = Some(state.stores.users.count_users().await?);
    resp.code = Some(CodeConfig {
        engine: val_or(rows, "code_execution.engine", json!("pyodide")),
        interpreter_engine: val_or(rows, "code_interpreter.engine", json!("pyodide")),
    });
    resp.file = Some(FileConfig {
        max_size: val_or(rows, "rag.file.max_size", Value::Null),
        max_count: val_or(rows, "rag.file.max_count", Value::Null),
        full_context: bool_or(rows, "rag.full_context", false)
            || bool_or(rows, "rag.bypass_embedding_and_retrieval", false),
        full_text_threshold: val_or(rows, "rag.full_context_char_threshold", Value::Null),
        full_text_threshold_type: val_or(rows, "rag.full_text_threshold_type", Value::Null),
        image_compression: ImageCompressionConfig {
            width: val_or(rows, "file.image_compression_width", Value::Null),
            height: val_or(rows, "file.image_compression_height", Value::Null),
        },
    });
    resp.permissions = Some(
        rows.get("user.permissions")
            .filter(|v| v.is_object())
            .cloned()
            .unwrap_or_else(|| json!({})),
    );
    resp.ui = Some(UiConfig {
        default_interface_settings: Some(val_or(
            rows,
            "ui.default_interface_settings",
            Value::Null,
        )),
        visibility: Some(val_or(rows, "ui.visibility", Value::Null)),
        pending_user_overlay_title: val_or(rows, "ui.pending_user_overlay_title", Value::Null),
        pending_user_overlay_content: val_or(rows, "ui.pending_user_overlay_content", Value::Null),
        response_watermark: Some(val_or(rows, "ui.watermark", Value::Null)),
    });
    Ok(())
}

fn apply_pending(resp: &mut AppConfigResponse, rows: &HashMap<&'static str, Value>) {
    resp.ui = Some(UiConfig {
        default_interface_settings: None,
        visibility: None,
        pending_user_overlay_title: val_or(rows, "ui.pending_user_overlay_title", Value::Null),
        pending_user_overlay_content: val_or(rows, "ui.pending_user_overlay_content", Value::Null),
        response_watermark: None,
    });
}
