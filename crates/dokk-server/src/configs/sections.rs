//! Typed config sections: each vendor form maps wire fields to dotted config
//! keys (`*_CONFIG_KEYS` in `routers/configs.py:55-93`).
use axum::extract::State;
use axum::response::Json;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::configs::routes::{require_admin, require_verified};
use crate::configs::types::{
    val_or, CodeExecutionForm, ConnectionsForm, ModelsDefaultsResponse, ModelsForm, SetBannersForm,
    SubagentsForm, SuggestionsForm, SuggestionsResponse,
};
use crate::error::ServerError;

pub(crate) type KeyMap = &'static [(&'static str, &'static str)];

const CONNECTIONS_KEYS: KeyMap = &[("ENABLE_BASE_MODELS_CACHE", "models.base_models_cache")];

const CODE_EXECUTION_KEYS: KeyMap = &[
    ("ENABLE_CODE_EXECUTION", "code_execution.enable"),
    ("CODE_EXECUTION_ENGINE", "code_execution.engine"),
    ("CODE_EXECUTION_JUPYTER_URL", "code_execution.jupyter.url"),
    ("CODE_EXECUTION_JUPYTER_AUTH", "code_execution.jupyter.auth"),
    (
        "CODE_EXECUTION_JUPYTER_AUTH_TOKEN",
        "code_execution.jupyter.auth_token",
    ),
    (
        "CODE_EXECUTION_JUPYTER_AUTH_PASSWORD",
        "code_execution.jupyter.auth_password",
    ),
    (
        "CODE_EXECUTION_JUPYTER_TIMEOUT",
        "code_execution.jupyter.timeout",
    ),
    ("ENABLE_CODE_INTERPRETER", "code_interpreter.enable"),
    ("CODE_INTERPRETER_ENGINE", "code_interpreter.engine"),
    (
        "CODE_INTERPRETER_PROMPT_TEMPLATE",
        "code_interpreter.prompt_template",
    ),
    (
        "CODE_INTERPRETER_JUPYTER_URL",
        "code_interpreter.jupyter.url",
    ),
    (
        "CODE_INTERPRETER_JUPYTER_AUTH",
        "code_interpreter.jupyter.auth",
    ),
    (
        "CODE_INTERPRETER_JUPYTER_AUTH_TOKEN",
        "code_interpreter.jupyter.auth_token",
    ),
    (
        "CODE_INTERPRETER_JUPYTER_AUTH_PASSWORD",
        "code_interpreter.jupyter.auth_password",
    ),
    (
        "CODE_INTERPRETER_JUPYTER_TIMEOUT",
        "code_interpreter.jupyter.timeout",
    ),
];

const MODELS_KEYS: KeyMap = &[
    ("DEFAULT_MODELS", "ui.default_models"),
    ("DEFAULT_PINNED_MODELS", "ui.default_pinned_models"),
    ("MODEL_ORDER_LIST", "ui.model_order_list"),
    ("DEFAULT_MODEL_METADATA", "models.default_metadata"),
    ("DEFAULT_MODEL_PARAMS", "models.default_params"),
];

const MODELS_DEFAULTS_KEYS: KeyMap = &[
    ("DEFAULT_MODEL_METADATA", "models.default_metadata"),
    ("DEFAULT_MODEL_PARAMS", "models.default_params"),
];

const SUBAGENTS_KEYS: KeyMap = &[
    ("ENABLE_SUBAGENTS", "subagents.enable"),
    ("SUBAGENTS_MAX_CONCURRENT", "subagents.max_concurrent"),
    ("SUBAGENTS_MAX_ASYNC", "subagents.max_async"),
    ("SUBAGENTS_MAX_ITERATIONS", "subagents.max_iterations"),
    ("SUBAGENTS_MAX_OUTPUT", "subagents.max_output"),
    ("SUBAGENTS_SYSTEM_PROMPT", "subagents.system_prompt"),
    ("SUBAGENTS_MODEL_IDS", "subagents.model_ids"),
];

const SUGGESTIONS_KEYS: KeyMap = &[
    ("suggestions", "ui.prompt_suggestions"),
    ("i18n", "ui.prompt_suggestions_i18n"),
];

async fn read_rows(
    state: &AppState,
    keys: KeyMap,
) -> Result<HashMap<&'static str, Value>, ServerError> {
    let storage: Vec<&str> = keys.iter().map(|(_, k)| *k).collect();
    let rows = state.stores.configs.get_many(&storage).await?;
    let by_key: HashMap<&str, &Value> = rows.iter().map(|r| (r.key.as_str(), &r.value)).collect();
    Ok(keys
        .iter()
        .filter_map(|(_, k)| by_key.get(k).map(|v| (*k, (*v).clone())))
        .collect())
}

fn entries_for(form: &impl Serialize, keys: KeyMap) -> Result<Vec<(String, Value)>, ServerError> {
    let wire = serde_json::to_value(form).map_err(|e| ServerError::Internal(e.to_string()))?;
    let Value::Object(map) = wire else {
        return Err(ServerError::Internal("config form is not an object".into()));
    };
    Ok(keys
        .iter()
        .filter_map(|(field, storage)| map.get(*field).map(|v| ((*storage).to_string(), v.clone())))
        .collect())
}

pub async fn get_connections(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<ConnectionsForm>, ServerError> {
    require_admin(&state, &auth).await?;
    let rows = read_rows(&state, CONNECTIONS_KEYS).await?;
    Ok(Json(ConnectionsForm::from_config(&rows)))
}

pub async fn set_connections(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(form): Json<ConnectionsForm>,
) -> Result<Json<ConnectionsForm>, ServerError> {
    require_admin(&state, &auth).await?;
    state
        .stores
        .configs
        .upsert(entries_for(&form, CONNECTIONS_KEYS)?)
        .await?;
    let rows = read_rows(&state, CONNECTIONS_KEYS).await?;
    Ok(Json(ConnectionsForm::from_config(&rows)))
}

pub async fn get_code_execution(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<CodeExecutionForm>, ServerError> {
    require_admin(&state, &auth).await?;
    let rows = read_rows(&state, CODE_EXECUTION_KEYS).await?;
    Ok(Json(CodeExecutionForm::from_config(&rows)))
}

pub async fn set_code_execution(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(form): Json<CodeExecutionForm>,
) -> Result<Json<CodeExecutionForm>, ServerError> {
    require_admin(&state, &auth).await?;
    state
        .stores
        .configs
        .upsert(entries_for(&form, CODE_EXECUTION_KEYS)?)
        .await?;
    let rows = read_rows(&state, CODE_EXECUTION_KEYS).await?;
    Ok(Json(CodeExecutionForm::from_config(&rows)))
}

pub async fn get_models(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<ModelsForm>, ServerError> {
    require_admin(&state, &auth).await?;
    let rows = read_rows(&state, MODELS_KEYS).await?;
    Ok(Json(ModelsForm::from_config(&rows)))
}

pub async fn set_models(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(form): Json<ModelsForm>,
) -> Result<Json<ModelsForm>, ServerError> {
    require_admin(&state, &auth).await?;
    for (field, value) in [
        ("DEFAULT_MODEL_METADATA", &form.default_model_metadata),
        ("DEFAULT_MODEL_PARAMS", &form.default_model_params),
    ] {
        if value
            .as_ref()
            .is_some_and(|v| !v.is_object() && !v.is_null())
        {
            return Err(ServerError::InvalidRequest(format!(
                "{field} must be an object or null"
            )));
        }
    }
    if let Some(params) = form.default_model_params.as_ref() {
        check_function_calling(params.get("function_calling"))?;
    }
    state
        .stores
        .configs
        .upsert(entries_for(&form, MODELS_KEYS)?)
        .await?;
    let rows = read_rows(&state, MODELS_KEYS).await?;
    Ok(Json(ModelsForm::from_config(&rows)))
}

pub async fn get_models_defaults(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<ModelsDefaultsResponse>, ServerError> {
    require_verified(&state, &auth).await?;
    let rows = read_rows(&state, MODELS_DEFAULTS_KEYS).await?;
    Ok(Json(ModelsDefaultsResponse::from_config(&rows)))
}

pub async fn get_subagents(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<SubagentsForm>, ServerError> {
    require_admin(&state, &auth).await?;
    let rows = read_rows(&state, SUBAGENTS_KEYS).await?;
    Ok(Json(SubagentsForm::from_config(&rows)))
}

pub async fn set_subagents(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(form): Json<SubagentsForm>,
) -> Result<Json<SubagentsForm>, ServerError> {
    require_admin(&state, &auth).await?;
    let normalized = SubagentsForm {
        enable_subagents: form.enable_subagents,
        subagents_max_concurrent: normalize_limit(form.subagents_max_concurrent, true)?,
        subagents_max_async: normalize_limit(form.subagents_max_async, true)?,
        subagents_max_iterations: normalize_limit(form.subagents_max_iterations, false)?,
        subagents_max_output: normalize_limit(form.subagents_max_output, false)?,
        subagents_system_prompt: form.subagents_system_prompt,
        subagents_model_ids: form.subagents_model_ids,
    };
    state
        .stores
        .configs
        .upsert(entries_for(&normalized, SUBAGENTS_KEYS)?)
        .await?;
    let rows = read_rows(&state, SUBAGENTS_KEYS).await?;
    Ok(Json(SubagentsForm::from_config(&rows)))
}

fn normalize_limit(value: Option<i64>, allow_unlimited: bool) -> Result<Option<i64>, ServerError> {
    match value {
        None | Some(0) => Ok(None),
        Some(-1) if allow_unlimited => Ok(None),
        Some(n) if n > 0 => Ok(Some(n)),
        Some(_) => Err(ServerError::InvalidRequest(
            "subagent limit must be positive".into(),
        )),
    }
}

pub async fn set_suggestions(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(form): Json<SuggestionsForm>,
) -> Result<Json<SuggestionsResponse>, ServerError> {
    require_admin(&state, &auth).await?;
    let suggestions =
        serde_json::to_value(form.suggestions).map_err(|e| ServerError::Internal(e.to_string()))?;
    let i18n = form.i18n.unwrap_or_else(|| json!({}));
    state
        .stores
        .configs
        .upsert(vec![
            ("ui.prompt_suggestions".to_string(), suggestions),
            ("ui.prompt_suggestions_i18n".to_string(), i18n),
        ])
        .await?;
    let rows = read_rows(&state, SUGGESTIONS_KEYS).await?;
    Ok(Json(SuggestionsResponse {
        suggestions: val_or(&rows, "ui.prompt_suggestions", Value::Null),
        i18n: val_or(&rows, "ui.prompt_suggestions_i18n", json!({})),
    }))
}

pub async fn get_banners(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Value>, ServerError> {
    require_verified(&state, &auth).await?;
    let row = state.stores.configs.get("ui.banners").await?;
    Ok(Json(row.map_or_else(|| json!([]), |r| r.value)))
}

pub async fn set_banners(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(form): Json<SetBannersForm>,
) -> Result<Json<Value>, ServerError> {
    require_admin(&state, &auth).await?;
    let value =
        serde_json::to_value(&form.banners).map_err(|e| ServerError::Internal(e.to_string()))?;
    state
        .stores
        .configs
        .upsert(vec![("ui.banners".to_string(), value)])
        .await?;
    let row = state.stores.configs.get("ui.banners").await?;
    Ok(Json(row.map_or_else(|| json!([]), |r| r.value)))
}

/// `function_calling` is the mode string `native` or `legacy`, or null when unset
/// (vendor `AdvancedParams.svelte:629-639`).
pub(crate) fn check_function_calling(value: Option<&Value>) -> Result<(), ServerError> {
    match value {
        None | Some(Value::Null) => Ok(()),
        Some(Value::String(mode)) if mode == "native" || mode == "legacy" => Ok(()),
        Some(_) => Err(ServerError::InvalidRequest(
            "DEFAULT_MODEL_PARAMS.function_calling must be \"native\", \"legacy\", or null".into(),
        )),
    }
}
