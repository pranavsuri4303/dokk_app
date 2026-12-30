//! Per-connection model discovery: `GET /api/v1/connections/{id}/models`.
//! Calls the upstream provider with the connection's decrypted key and never
//! logs or returns the key. openai → `GET {url}/models`; ollama →
//! `GET {url}/api/tags`; mcp/acp → 400 unsupported.
#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]

use std::time::Duration;

use axum::extract::{Path, State};
use axum::response::Json;
use serde::Serialize;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::store::ConnectionRecord;

use super::crypto;

const MAX_MODELS: usize = 200;

/// One upstream model offered by a connection.
#[derive(Debug, Serialize)]
pub struct DiscoveredModel {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owned_by: Option<String>,
}

/// Response envelope for `GET /api/v1/connections/{id}/models`.
#[derive(Debug, Serialize)]
pub struct ConnectionModelsResponse {
    pub models: Vec<DiscoveredModel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
}

/// # Errors
///
/// Returns `ServerError` on ownership miss, missing key, unsupported kind, or
/// upstream failure.
pub async fn list_connection_models(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ConnectionModelsResponse>, ServerError> {
    let connection = state
        .stores
        .connections
        .get_connection_owned(id, auth.user_id)
        .await?
        .ok_or_else(|| ServerError::NotFound("connection not found".into()))?;

    let models = discover(&connection).await?;
    let truncated = (models.len() > MAX_MODELS).then_some(true);
    let models = models.into_iter().take(MAX_MODELS).collect();
    Ok(Json(ConnectionModelsResponse { models, truncated }))
}

/// Fetch + parse the upstream model list for one connection.
async fn discover(connection: &ConnectionRecord) -> Result<Vec<DiscoveredModel>, ServerError> {
    match connection.kind.as_str() {
        "openai" => {
            let key = crypto::optional_connection_key(connection)?;
            let url = format!("{}/models", connection.url.trim_end_matches('/'));
            let body = get_json(&url, key.as_deref()).await?;
            Ok(parse_openai_models(&body))
        }
        "ollama" => {
            let url = format!("{}/api/tags", connection.url.trim_end_matches('/'));
            let body = get_json(&url, None).await?;
            Ok(parse_ollama_models(&body))
        }
        other => Err(ServerError::InvalidRequest(format!(
            "model discovery is not supported for kind '{other}'"
        ))),
    }
}

/// GET a JSON body from `url`, with an optional bearer token, 10s timeout.
/// The key is never included in error messages.
async fn get_json(url: &str, bearer: Option<&str>) -> Result<serde_json::Value, ServerError> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| ServerError::Downstream(format!("failed to build http client: {e}")))?;
    let mut req = client.get(url);
    if let Some(key) = bearer {
        req = req.bearer_auth(key);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| ServerError::Downstream(format!("upstream unreachable: {e}")))?;
    if !resp.status().is_success() {
        return Err(ServerError::Downstream(format!(
            "upstream returned HTTP {}",
            resp.status().as_u16()
        )));
    }
    resp.json().await.map_err(|e| {
        ServerError::Downstream(format!("upstream returned an unexpected response: {e}"))
    })
}

/// Parse `OpenAI` `/models` → `{data:[{id, name?, owned_by?}]}`.
pub(crate) fn parse_openai_models(body: &serde_json::Value) -> Vec<DiscoveredModel> {
    body["data"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| {
                    Some(DiscoveredModel {
                        id: m["id"].as_str()?.to_string(),
                        name: m["name"].as_str().map(String::from),
                        owned_by: m["owned_by"].as_str().map(String::from),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Parse Ollama `/api/tags` → `{models:[{name}]}`. Ids carry the `ollama:`
/// prefix to match the native model convention.
pub(crate) fn parse_ollama_models(body: &serde_json::Value) -> Vec<DiscoveredModel> {
    body["models"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|m| {
                    let name = m["name"].as_str()?.to_string();
                    Some(DiscoveredModel {
                        id: format!("ollama:{name}"),
                        name: Some(name),
                        owned_by: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}
