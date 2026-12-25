//! Wire types for the configs domain. Field names/keys mirror vendor pydantic
//! models (`routers/configs.py`, `config.py:2328-2335`, `main.py:2378-2703`).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap};

type Rows<'a> = HashMap<&'a str, Value>;

pub(crate) fn val_or(rows: &Rows<'_>, key: &str, default: Value) -> Value {
    rows.get(key).cloned().unwrap_or(default)
}

pub(crate) fn bool_or(rows: &Rows<'_>, key: &str, default: bool) -> bool {
    rows.get(key).and_then(Value::as_bool).unwrap_or(default)
}

pub(crate) fn str_or(rows: &Rows<'_>, key: &str, default: &str) -> String {
    rows.get(key)
        .and_then(Value::as_str)
        .unwrap_or(default)
        .to_string()
}

fn opt_str(rows: &Rows<'_>, key: &str) -> Option<String> {
    rows.get(key).and_then(Value::as_str).map(str::to_string)
}

fn opt_value(rows: &Rows<'_>, key: &str) -> Value {
    rows.get(key).cloned().unwrap_or(Value::Null)
}

// ── KV endpoints ─────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct ImportConfigForm {
    pub config: Map<String, Value>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct InterfaceVisibilityForm {
    pub visibility: BTreeMap<String, bool>,
}

impl InterfaceVisibilityForm {
    pub(crate) fn visibility_value(&self) -> Value {
        serde_json::to_value(&self.visibility).unwrap_or_else(|_| Value::Object(Map::new()))
    }
}

// ── Connections ──────────────────────────────────────────────────────────

#[derive(Debug, Deserialize, Serialize)]
pub struct ConnectionsForm {
    #[serde(rename = "ENABLE_BASE_MODELS_CACHE")]
    pub enable_base_models_cache: bool,
}

impl ConnectionsForm {
    pub(crate) fn from_config(rows: &Rows<'_>) -> Self {
        Self {
            enable_base_models_cache: bool_or(rows, "models.base_models_cache", false),
        }
    }
}

// ── Code execution (routers/configs.py:680-695) ──────────────────────────

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub struct CodeExecutionForm {
    pub enable_code_execution: bool,
    pub code_execution_engine: String,
    #[serde(default)]
    pub code_execution_jupyter_url: Option<String>,
    #[serde(default)]
    pub code_execution_jupyter_auth: Option<String>,
    #[serde(default)]
    pub code_execution_jupyter_auth_token: Option<String>,
    #[serde(default)]
    pub code_execution_jupyter_auth_password: Option<String>,
    #[serde(default)]
    pub code_execution_jupyter_timeout: Option<i64>,
    pub enable_code_interpreter: bool,
    pub code_interpreter_engine: String,
    #[serde(default)]
    pub code_interpreter_prompt_template: Option<String>,
    #[serde(default)]
    pub code_interpreter_jupyter_url: Option<String>,
    #[serde(default)]
    pub code_interpreter_jupyter_auth: Option<String>,
    #[serde(default)]
    pub code_interpreter_jupyter_auth_token: Option<String>,
    #[serde(default)]
    pub code_interpreter_jupyter_auth_password: Option<String>,
    #[serde(default)]
    pub code_interpreter_jupyter_timeout: Option<i64>,
}

impl CodeExecutionForm {
    pub(crate) fn from_config(rows: &Rows<'_>) -> Self {
        Self {
            enable_code_execution: bool_or(rows, "code_execution.enable", true),
            code_execution_engine: str_or(rows, "code_execution.engine", "pyodide"),
            code_execution_jupyter_url: opt_str(rows, "code_execution.jupyter.url"),
            code_execution_jupyter_auth: opt_str(rows, "code_execution.jupyter.auth"),
            code_execution_jupyter_auth_token: opt_str(rows, "code_execution.jupyter.auth_token"),
            code_execution_jupyter_auth_password: opt_str(
                rows,
                "code_execution.jupyter.auth_password",
            ),
            code_execution_jupyter_timeout: rows
                .get("code_execution.jupyter.timeout")
                .and_then(Value::as_i64),
            enable_code_interpreter: bool_or(rows, "code_interpreter.enable", true),
            code_interpreter_engine: str_or(rows, "code_interpreter.engine", "pyodide"),
            code_interpreter_prompt_template: opt_str(rows, "code_interpreter.prompt_template"),
            code_interpreter_jupyter_url: opt_str(rows, "code_interpreter.jupyter.url"),
            code_interpreter_jupyter_auth: opt_str(rows, "code_interpreter.jupyter.auth"),
            code_interpreter_jupyter_auth_token: opt_str(
                rows,
                "code_interpreter.jupyter.auth_token",
            ),
            code_interpreter_jupyter_auth_password: opt_str(
                rows,
                "code_interpreter.jupyter.auth_password",
            ),
            code_interpreter_jupyter_timeout: rows
                .get("code_interpreter.jupyter.timeout")
                .and_then(Value::as_i64),
        }
    }
}

// ── Models (routers/configs.py:726-731) ──────────────────────────────────

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub struct ModelsForm {
    #[serde(default)]
    pub default_models: Option<String>,
    #[serde(default)]
    pub default_pinned_models: Option<String>,
    #[serde(default)]
    pub model_order_list: Option<Vec<String>>,
    #[serde(default)]
    pub default_model_metadata: Option<Value>,
    #[serde(default)]
    pub default_model_params: Option<Value>,
}

impl ModelsForm {
    pub(crate) fn from_config(rows: &Rows<'_>) -> Self {
        let order_list = rows
            .get("ui.model_order_list")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            });
        Self {
            default_models: opt_str(rows, "ui.default_models"),
            default_pinned_models: opt_str(rows, "ui.default_pinned_models"),
            model_order_list: order_list,
            default_model_metadata: rows
                .get("models.default_metadata")
                .filter(|v| !v.is_null())
                .cloned(),
            default_model_params: rows
                .get("models.default_params")
                .filter(|v| !v.is_null())
                .cloned(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ModelsDefaultsResponse {
    #[serde(rename = "DEFAULT_MODEL_METADATA")]
    pub default_model_metadata: Value,
    #[serde(rename = "DEFAULT_FUNCTION_CALLING")]
    pub default_function_calling: Value,
}

impl ModelsDefaultsResponse {
    pub(crate) fn from_config(rows: &Rows<'_>) -> Self {
        Self {
            default_model_metadata: opt_value(rows, "models.default_metadata"),
            default_function_calling: rows
                .get("models.default_params")
                .and_then(|v| v.get("function_calling"))
                .cloned()
                .unwrap_or(Value::Null),
        }
    }
}

// ── Subagents (routers/configs.py:766-774) ───────────────────────────────

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub struct SubagentsForm {
    pub enable_subagents: bool,
    #[serde(default)]
    pub subagents_max_concurrent: Option<i64>,
    #[serde(default)]
    pub subagents_max_async: Option<i64>,
    #[serde(default)]
    pub subagents_max_iterations: Option<i64>,
    #[serde(default)]
    pub subagents_max_output: Option<i64>,
    pub subagents_system_prompt: String,
    #[serde(default)]
    pub subagents_model_ids: Vec<String>,
}

impl SubagentsForm {
    pub(crate) fn from_config(rows: &Rows<'_>) -> Self {
        let model_ids = rows
            .get("subagents.model_ids")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Self {
            enable_subagents: bool_or(rows, "subagents.enable", false),
            subagents_max_concurrent: rows.get("subagents.max_concurrent").and_then(Value::as_i64),
            subagents_max_async: rows.get("subagents.max_async").and_then(Value::as_i64),
            subagents_max_iterations: rows.get("subagents.max_iterations").and_then(Value::as_i64),
            subagents_max_output: rows.get("subagents.max_output").and_then(Value::as_i64),
            subagents_system_prompt: str_or(rows, "subagents.system_prompt", ""),
            subagents_model_ids: model_ids,
        }
    }
}

// ── Suggestions (routers/configs.py:965-998) ─────────────────────────────

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PromptSuggestion {
    pub title: Vec<String>,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct SuggestionsForm {
    #[serde(default)]
    pub suggestions: Option<Vec<PromptSuggestion>>,
    #[serde(default)]
    pub i18n: Option<Value>,
}

#[derive(Debug, Serialize)]
pub struct SuggestionsResponse {
    pub suggestions: Value,
    pub i18n: Value,
}

// ── Banners (config.py:2328-2335; routers/configs.py:1004-1033) ──────────

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BannerModel {
    #[serde(default)]
    pub i18n: Option<Value>,
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub title: Option<String>,
    pub content: String,
    pub dismissible: bool,
    pub timestamp: i64,
}

#[derive(Debug, Deserialize)]
pub struct SetBannersForm {
    pub banners: Vec<BannerModel>,
}

// ── GET /api/config (main.py:2378-2703) ──────────────────────────────────

#[derive(Debug, Serialize)]
pub struct OAuthPublicConfig {
    pub providers: Map<String, Value>,
    pub auto_redirect: Value,
}

// Wire shape mirrors the vendor features block (main.py:2514-2609): every flag is a boolean.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Serialize)]
pub struct FeaturesConfig {
    pub slim: bool,
    pub auth_sessions: bool,
    pub browser_session_idle_timeout: i64,
    pub tether: bool,
    pub auth: bool,
    pub auth_trusted_header: bool,
    pub enable_signup_password_confirmation: bool,
    pub enable_ldap: bool,
    pub enable_signup: bool,
    pub enable_login_form: bool,
    pub enable_websocket: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enable_api_keys: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enable_password_change_form: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enable_folders: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder_max_file_count: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enable_subagents: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct CodeConfig {
    pub engine: Value,
    pub interpreter_engine: Value,
}

#[derive(Debug, Serialize)]
pub struct ImageCompressionConfig {
    pub width: Value,
    pub height: Value,
}

#[derive(Debug, Serialize)]
pub struct FileConfig {
    pub max_size: Value,
    pub max_count: Value,
    pub full_context: bool,
    pub full_text_threshold: Value,
    pub full_text_threshold_type: Value,
    pub image_compression: ImageCompressionConfig,
}

#[derive(Debug, Serialize)]
pub struct UiConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_interface_settings: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visibility: Option<Value>,
    pub pending_user_overlay_title: Value,
    pub pending_user_overlay_content: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_watermark: Option<Value>,
}

#[derive(Debug, Serialize)]
pub struct AppConfigResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub onboarding: Option<bool>,
    pub status: bool,
    pub name: String,
    pub version: String,
    pub default_locale: String,
    pub i18n: Value,
    pub oauth: OAuthPublicConfig,
    pub features: FeaturesConfig,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_models: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback_default_models: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_pinned_models: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_prompt_suggestions: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_prompt_suggestions_i18n: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_count: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<CodeConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<FileConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ui: Option<UiConfig>,
}
