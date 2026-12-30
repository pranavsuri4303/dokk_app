//! Wire types for the `configs` domain.
//!
//! Section-form fields use `SCREAMING_SNAKE_CASE` as on the wire
//! (vendor `routers/configs.py`). The `AppConfigResponse` type
//! accepts both Dokk-server responses and vendor server responses via
//! `#[serde(flatten)]` on `ConfigFeatures.extra`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

// ── GET /api/config ──────────────────────────────────────────────────────

/// OAuth block of `GET /api/config` (`main.py:2504-2513`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigOAuthPublic {
    /// `{name: display_name}` — `{}` when OAuth is disabled.
    pub providers: BTreeMap<String, String>,
    pub auto_redirect: Option<bool>,
}

/// Feature flags from `GET /api/config` (`main.py:2514-2609`).
///
/// 11 public fields are always present; 5 authenticated fields are added
/// for verified users. `extra` absorbs any vendor-only flags (rule 4: not
/// projected by Dokk server, do not rely on them).
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigFeatures {
    pub slim: bool,
    pub auth_sessions: bool,
    /// Seconds; -1 = disabled.
    pub browser_session_idle_timeout: i64,
    pub tether: bool,
    pub auth: bool,
    pub auth_trusted_header: bool,
    pub enable_signup_password_confirmation: bool,
    pub enable_ldap: Option<bool>,
    pub enable_signup: bool,
    pub enable_login_form: Option<bool>,
    pub enable_websocket: bool,
    // Dokk-projected authenticated fields
    #[serde(default)]
    pub enable_api_keys: Option<bool>,
    #[serde(default)]
    pub enable_password_change_form: Option<bool>,
    #[serde(default)]
    pub enable_folders: Option<bool>,
    /// Vendor type `int | str | null` (config `folders.max_file_count`).
    #[serde(default)]
    pub folder_max_file_count: Option<Value>,
    #[serde(default)]
    pub enable_subagents: Option<bool>,
    /// Vendor-only flags not projected by Dokk (rule 4).
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

/// Response from `GET /api/config` (`main.py:2497-2703`).
///
/// Base keys always present; verified block (`default_models` …) only for
/// `admin|user`; `onboarding` only for anonymous callers when no users exist.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigAppResponse {
    pub status: bool,
    pub name: String,
    pub version: String,
    pub default_locale: String,
    pub i18n: Value,
    pub oauth: ConfigOAuthPublic,
    pub features: ConfigFeatures,
    #[serde(default)]
    pub onboarding: Option<bool>,
    #[serde(default)]
    pub default_models: Option<String>,
    #[serde(default)]
    pub fallback_default_models: Option<String>,
    #[serde(default)]
    pub default_pinned_models: Option<String>,
    #[serde(default)]
    pub default_prompt_suggestions: Option<Value>,
    #[serde(default)]
    pub default_prompt_suggestions_i18n: Option<Value>,
    #[serde(default)]
    pub user_count: Option<i64>,
    #[serde(default)]
    pub code: Option<Value>,
    #[serde(default)]
    pub file: Option<Value>,
    #[serde(default)]
    pub permissions: Option<Value>,
    #[serde(default)]
    pub ui: Option<Value>,
}

// ── KV endpoints ─────────────────────────────────────────────────────────

/// Body of `POST /api/v1/configs/import` (`routers/configs.py:110-111`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigImportForm {
    /// Arbitrary dotted-key → JSON-value map upserted into the config table.
    pub config: serde_json::Map<String, Value>,
}

/// `{section_id: visible}` body/echo for `POST /interface/visibility`
/// (`routers/configs.py:146-147`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigVisibilityForm {
    pub visibility: BTreeMap<String, bool>,
}

/// `{dotted.key: value}` map returned by `/export`, `/import`, `/namespace`.
pub type ConfigValueMap = serde_json::Map<String, Value>;

// ── Section forms ─────────────────────────────────────────────────────────

/// `GET/POST /connections` form (`routers/configs.py:55-57`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigConnectionsForm {
    #[serde(rename = "ENABLE_BASE_MODELS_CACHE")]
    pub enable_base_models_cache: bool,
}

/// `GET/POST /code_execution` form — 15 fields (`routers/configs.py:58-74`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigCodeInterpreterForm {
    #[serde(rename = "ENABLE_CODE_EXECUTION")]
    pub enable_code_execution: bool,
    #[serde(rename = "CODE_EXECUTION_ENGINE")]
    pub code_execution_engine: String,
    #[serde(default, rename = "CODE_EXECUTION_JUPYTER_URL")]
    pub code_execution_jupyter_url: Option<String>,
    #[serde(default, rename = "CODE_EXECUTION_JUPYTER_AUTH")]
    pub code_execution_jupyter_auth: Option<String>,
    #[serde(default, rename = "CODE_EXECUTION_JUPYTER_AUTH_TOKEN")]
    pub code_execution_jupyter_auth_token: Option<String>,
    #[serde(default, rename = "CODE_EXECUTION_JUPYTER_AUTH_PASSWORD")]
    pub code_execution_jupyter_auth_password: Option<String>,
    #[serde(default, rename = "CODE_EXECUTION_JUPYTER_TIMEOUT")]
    pub code_execution_jupyter_timeout: Option<i64>,
    #[serde(rename = "ENABLE_CODE_INTERPRETER")]
    pub enable_code_interpreter: bool,
    #[serde(rename = "CODE_INTERPRETER_ENGINE")]
    pub code_interpreter_engine: String,
    #[serde(default, rename = "CODE_INTERPRETER_PROMPT_TEMPLATE")]
    pub code_interpreter_prompt_template: Option<String>,
    #[serde(default, rename = "CODE_INTERPRETER_JUPYTER_URL")]
    pub code_interpreter_jupyter_url: Option<String>,
    #[serde(default, rename = "CODE_INTERPRETER_JUPYTER_AUTH")]
    pub code_interpreter_jupyter_auth: Option<String>,
    #[serde(default, rename = "CODE_INTERPRETER_JUPYTER_AUTH_TOKEN")]
    pub code_interpreter_jupyter_auth_token: Option<String>,
    #[serde(default, rename = "CODE_INTERPRETER_JUPYTER_AUTH_PASSWORD")]
    pub code_interpreter_jupyter_auth_password: Option<String>,
    #[serde(default, rename = "CODE_INTERPRETER_JUPYTER_TIMEOUT")]
    pub code_interpreter_jupyter_timeout: Option<i64>,
}

/// `GET/POST /models` form — 5 fields (`routers/configs.py:75-81`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigModelsForm {
    #[serde(default, rename = "DEFAULT_MODELS")]
    pub default_models: Option<String>,
    #[serde(default, rename = "DEFAULT_PINNED_MODELS")]
    pub default_pinned_models: Option<String>,
    #[serde(default, rename = "MODEL_ORDER_LIST")]
    pub model_order_list: Option<Vec<String>>,
    #[serde(default, rename = "DEFAULT_MODEL_METADATA")]
    pub default_model_metadata: Option<Value>,
    #[serde(default, rename = "DEFAULT_MODEL_PARAMS")]
    pub default_model_params: Option<Value>,
}

/// `GET /models/defaults` response (`routers/configs.py:734-739`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigModelsDefaults {
    #[serde(rename = "DEFAULT_MODEL_METADATA")]
    pub default_model_metadata: Option<Value>,
    /// `models.default_params['function_calling']`: `"native"`, `"legacy"`, or null
    /// (vendor `AdvancedParams.svelte:629-639`).
    #[serde(rename = "DEFAULT_FUNCTION_CALLING")]
    pub default_function_calling: Option<String>,
}

/// `GET/POST /subagents` form — 7 fields (`routers/configs.py:82-90`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigSubagentsForm {
    #[serde(rename = "ENABLE_SUBAGENTS")]
    pub enable_subagents: bool,
    #[serde(default, rename = "SUBAGENTS_MAX_CONCURRENT")]
    pub subagents_max_concurrent: Option<i64>,
    #[serde(default, rename = "SUBAGENTS_MAX_ASYNC")]
    pub subagents_max_async: Option<i64>,
    #[serde(default, rename = "SUBAGENTS_MAX_ITERATIONS")]
    pub subagents_max_iterations: Option<i64>,
    #[serde(default, rename = "SUBAGENTS_MAX_OUTPUT")]
    pub subagents_max_output: Option<i64>,
    #[serde(rename = "SUBAGENTS_SYSTEM_PROMPT")]
    pub subagents_system_prompt: String,
    #[serde(default, rename = "SUBAGENTS_MODEL_IDS")]
    pub subagents_model_ids: Vec<String>,
}

// ── Suggestions ───────────────────────────────────────────────────────────

/// One prompt suggestion (`routers/configs.py:965-967`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigPromptSuggestion {
    pub title: Vec<String>,
    pub content: String,
}

/// Body of `POST /suggestions` (`routers/configs.py:970-972`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigSetSuggestionsForm {
    pub suggestions: Option<Vec<ConfigPromptSuggestion>>,
    #[serde(default)]
    pub i18n: Option<Value>,
}

/// Response from `POST /suggestions` (`routers/configs.py:998`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigSuggestionsResponse {
    pub suggestions: Option<Value>,
    pub i18n: Value,
}

// ── Banners ───────────────────────────────────────────────────────────────

/// One banner row (`config.py:2328-2335`). `timestamp` is epoch **SECONDS**.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigBanner {
    #[serde(default)]
    pub i18n: Option<Value>,
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub title: Option<String>,
    pub content: String,
    pub dismissible: bool,
    /// Epoch **SECONDS**.
    pub timestamp: i64,
}

/// Body of `POST /banners` (`routers/configs.py:1004-1005`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConfigSetBannersForm {
    pub banners: Vec<ConfigBanner>,
}
