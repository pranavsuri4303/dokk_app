//! Wire-shape tests for the configs domain (R4).
use std::sync::Arc;

use serde_json::json;

use crate::auth::AuthSource;
use crate::mock::MockTransport;
use crate::transport::HttpMethod;

use super::core::ConfigsResource;
use super::types::{
    ConfigBanner, ConfigCodeInterpreterForm, ConfigConnectionsForm, ConfigImportForm,
    ConfigModelsForm, ConfigSetBannersForm, ConfigSetSuggestionsForm, ConfigSubagentsForm,
    ConfigVisibilityForm,
};

fn resource(mock: &Arc<MockTransport>) -> ConfigsResource {
    ConfigsResource::new(mock.clone(), AuthSource::Anonymous)
}

// ── GET /api/config ──────────────────────────────────────────────────────

#[tokio::test]
async fn get_app_config_path_and_method() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/config",
        200,
        json!({
            "status": true,
            "name": "Dokk",
            "version": "0.1.0",
            "default_locale": "en",
            "i18n": {},
            "oauth": {"providers": {}, "auto_redirect": null},
            "features": {
                "slim": false,
                "auth_sessions": true,
                "browser_session_idle_timeout": -1,
                "tether": false,
                "auth": true,
                "auth_trusted_header": false,
                "enable_signup_password_confirmation": false,
                "enable_ldap": null,
                "enable_signup": true,
                "enable_login_form": null,
                "enable_websocket": true
            }
        }),
    );
    let resp = resource(&mock).get_app_config().await.unwrap();
    assert!(resp.status);
    assert_eq!(resp.name, "Dokk");
    assert!(resp.features.auth_sessions);
    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/config");
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

// ── GET /api/v1/configs/export ────────────────────────────────────────────

#[tokio::test]
async fn export_path_and_method() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/configs/export",
        200,
        json!({"ui.default_locale": "en"}),
    );
    let map = resource(&mock).export().await.unwrap();
    assert_eq!(map["ui.default_locale"], json!("en"));
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/configs/export");
}

// ── POST /api/v1/configs/import ───────────────────────────────────────────

#[tokio::test]
async fn import_config_sends_config_field() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/configs/import",
        200,
        json!({"ui.default_locale": "fr"}),
    );
    let mut config = serde_json::Map::new();
    config.insert("ui.default_locale".into(), json!("fr"));
    let form = ConfigImportForm { config };
    resource(&mock).import_config(form).await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, "/api/v1/configs/import");
    let body = calls[0].body.as_ref().unwrap();
    assert!(body.get("config").is_some());
    assert_eq!(body["config"]["ui.default_locale"], json!("fr"));
}

// ── GET /api/v1/configs/namespace/{namespace} ─────────────────────────────

#[tokio::test]
async fn get_namespace_encodes_path_segment() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/configs/namespace/ui",
        200,
        json!({"ui.default_locale": "en"}),
    );
    resource(&mock).get_namespace("ui").await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/configs/namespace/ui");
}

// ── POST /api/v1/configs/interface/visibility ─────────────────────────────

#[tokio::test]
async fn set_interface_visibility_sends_and_echoes() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/configs/interface/visibility",
        200,
        json!({"visibility": {"chat": true, "models": false}}),
    );
    let mut vis = std::collections::BTreeMap::new();
    vis.insert("chat".into(), true);
    vis.insert("models".into(), false);
    let form = ConfigVisibilityForm { visibility: vis };
    let resp = resource(&mock)
        .set_interface_visibility(form)
        .await
        .unwrap();
    assert!(resp.visibility["chat"]);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, "/api/v1/configs/interface/visibility");
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["visibility"]["chat"], json!(true));
}

// ── GET /api/v1/configs/connections ──────────────────────────────────────

#[tokio::test]
async fn get_connections_path_and_shape() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/configs/connections",
        200,
        json!({"ENABLE_BASE_MODELS_CACHE": false}),
    );
    let resp = resource(&mock).get_connections().await.unwrap();
    assert!(!resp.enable_base_models_cache);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/configs/connections");
}

// ── POST /api/v1/configs/connections ─────────────────────────────────────

#[tokio::test]
async fn set_connections_sends_screaming_snake_field() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/configs/connections",
        200,
        json!({"ENABLE_BASE_MODELS_CACHE": true}),
    );
    let form = ConfigConnectionsForm {
        enable_base_models_cache: true,
    };
    resource(&mock).set_connections(form).await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["ENABLE_BASE_MODELS_CACHE"], json!(true));
}

// ── GET /api/v1/configs/code_execution ───────────────────────────────────

#[tokio::test]
async fn get_code_execution_parses_form() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/configs/code_execution",
        200,
        json!({
            "ENABLE_CODE_EXECUTION": true,
            "CODE_EXECUTION_ENGINE": "pyodide",
            "ENABLE_CODE_INTERPRETER": true,
            "CODE_INTERPRETER_ENGINE": "pyodide"
        }),
    );
    let resp = resource(&mock).get_code_execution().await.unwrap();
    assert!(resp.enable_code_execution);
    assert_eq!(resp.code_execution_engine, "pyodide");
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/configs/code_execution");
}

// ── POST /api/v1/configs/code_execution ──────────────────────────────────

#[tokio::test]
async fn set_code_execution_sends_all_required_fields() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/configs/code_execution",
        200,
        json!({
            "ENABLE_CODE_EXECUTION": false,
            "CODE_EXECUTION_ENGINE": "jupyter",
            "ENABLE_CODE_INTERPRETER": false,
            "CODE_INTERPRETER_ENGINE": "jupyter"
        }),
    );
    let form = ConfigCodeInterpreterForm {
        enable_code_execution: false,
        code_execution_engine: "jupyter".into(),
        code_execution_jupyter_url: None,
        code_execution_jupyter_auth: None,
        code_execution_jupyter_auth_token: None,
        code_execution_jupyter_auth_password: None,
        code_execution_jupyter_timeout: None,
        enable_code_interpreter: false,
        code_interpreter_engine: "jupyter".into(),
        code_interpreter_prompt_template: None,
        code_interpreter_jupyter_url: None,
        code_interpreter_jupyter_auth: None,
        code_interpreter_jupyter_auth_token: None,
        code_interpreter_jupyter_auth_password: None,
        code_interpreter_jupyter_timeout: None,
    };
    resource(&mock).set_code_execution(form).await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, "/api/v1/configs/code_execution");
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["ENABLE_CODE_EXECUTION"], json!(false));
    assert_eq!(body["CODE_EXECUTION_ENGINE"], json!("jupyter"));
}

// ── GET /api/v1/configs/models ────────────────────────────────────────────

#[tokio::test]
async fn get_models_path_and_shape() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/configs/models",
        200,
        json!({"DEFAULT_MODELS": "qwen4-max"}),
    );
    let resp = resource(&mock).get_models().await.unwrap();
    assert_eq!(resp.default_models.as_deref(), Some("qwen4-max"));
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/configs/models");
}

// ── POST /api/v1/configs/models ───────────────────────────────────────────

#[tokio::test]
async fn set_models_sends_screaming_snake_fields() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/configs/models",
        200,
        json!({"DEFAULT_MODELS": "qwen4-max"}),
    );
    let form = ConfigModelsForm {
        default_models: Some("qwen4-max".into()),
        ..Default::default()
    };
    resource(&mock).set_models(form).await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["DEFAULT_MODELS"], json!("qwen4-max"));
}

// ── GET /api/v1/configs/models/defaults ──────────────────────────────────

#[tokio::test]
async fn get_models_defaults_path_and_shape() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/configs/models/defaults",
        200,
        json!({"DEFAULT_MODEL_METADATA": null, "DEFAULT_FUNCTION_CALLING": null}),
    );
    let resp = resource(&mock).get_models_defaults().await.unwrap();
    assert!(resp.default_model_metadata.is_none());
    assert!(resp.default_function_calling.is_none());
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/configs/models/defaults");
}

// ── GET /api/v1/configs/subagents ─────────────────────────────────────────

#[tokio::test]
async fn get_subagents_path_and_shape() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/configs/subagents",
        200,
        json!({
            "ENABLE_SUBAGENTS": false,
            "SUBAGENTS_SYSTEM_PROMPT": "",
            "SUBAGENTS_MODEL_IDS": []
        }),
    );
    let resp = resource(&mock).get_subagents().await.unwrap();
    assert!(!resp.enable_subagents);
    assert_eq!(resp.subagents_model_ids, Vec::<String>::new());
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/configs/subagents");
}

// ── POST /api/v1/configs/subagents ────────────────────────────────────────

#[tokio::test]
async fn set_subagents_sends_required_fields() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/configs/subagents",
        200,
        json!({
            "ENABLE_SUBAGENTS": true,
            "SUBAGENTS_SYSTEM_PROMPT": "be helpful",
            "SUBAGENTS_MODEL_IDS": ["qwen3.8-flash"]
        }),
    );
    let form = ConfigSubagentsForm {
        enable_subagents: true,
        subagents_max_concurrent: None,
        subagents_max_async: None,
        subagents_max_iterations: None,
        subagents_max_output: None,
        subagents_system_prompt: "be helpful".into(),
        subagents_model_ids: vec!["qwen3.8-flash".into()],
    };
    resource(&mock).set_subagents(form).await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, "/api/v1/configs/subagents");
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["ENABLE_SUBAGENTS"], json!(true));
    assert_eq!(body["SUBAGENTS_SYSTEM_PROMPT"], json!("be helpful"));
}

// ── POST /api/v1/configs/suggestions ─────────────────────────────────────

#[tokio::test]
async fn set_suggestions_sends_body_and_parses_lowercase_response() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/configs/suggestions",
        200,
        json!({"suggestions": null, "i18n": {}}),
    );
    let form = ConfigSetSuggestionsForm {
        suggestions: None,
        i18n: None,
    };
    let resp = resource(&mock).set_suggestions(form).await.unwrap();
    assert!(resp.suggestions.is_none());
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, "/api/v1/configs/suggestions");
    let body = calls[0].body.as_ref().unwrap();
    // lowercase field names per SetDefaultSuggestionsForm contract
    assert!(body.get("suggestions").is_some());
}

// ── GET /api/v1/configs/banners ───────────────────────────────────────────

#[tokio::test]
async fn get_banners_parses_array_with_seconds_timestamp() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/configs/banners",
        200,
        json!([{
            "id": "b1",
            "type": "info",
            "content": "Maintenance tonight",
            "dismissible": true,
            "timestamp": 1_720_000_000_i64
        }]),
    );
    let banners = resource(&mock).get_banners().await.unwrap();
    assert_eq!(banners.len(), 1);
    assert_eq!(banners[0].id, "b1");
    // timestamp is epoch SECONDS
    assert_eq!(banners[0].timestamp, 1_720_000_000);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/configs/banners");
}

// ── POST /api/v1/configs/banners ──────────────────────────────────────────

#[tokio::test]
async fn set_banners_sends_banners_field_and_returns_list() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/configs/banners",
        200,
        json!([{
            "id": "b2",
            "type": "warning",
            "content": "Upgrade available",
            "dismissible": false,
            "timestamp": 1_720_000_100_i64
        }]),
    );
    let form = ConfigSetBannersForm {
        banners: vec![ConfigBanner {
            id: "b2".into(),
            kind: "warning".into(),
            content: "Upgrade available".into(),
            dismissible: false,
            timestamp: 1_720_000_100,
            title: None,
            i18n: None,
        }],
    };
    let result = resource(&mock).set_banners(form).await.unwrap();
    assert_eq!(result[0].id, "b2");
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, "/api/v1/configs/banners");
    let body = calls[0].body.as_ref().unwrap();
    assert!(body.get("banners").is_some());
    assert_eq!(body["banners"][0]["id"], json!("b2"));
}
