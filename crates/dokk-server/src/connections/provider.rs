//! Per-user provider resolution at completion time. Resolves a `ModelRecord`
//! to a concrete [`Provider`] + upstream model id using the caller's own
//! connections (Open WebUI-style per-user credentials), falling back to the
//! global env providers only when the user has no matching connection.
#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]

use std::sync::Arc;

use uuid::Uuid;

use crate::app::AppState;
use crate::completions::providers::{DemoProvider, OllamaProvider, OpenAiProvider, Provider};
use crate::error::ServerError;
use crate::store::{ConnectionRecord, ModelRecord};

use super::crypto;

/// A resolved provider plus the upstream model id to send it.
pub struct ResolvedProvider {
    pub provider: Arc<dyn Provider>,
    pub model: String,
}

/// Resolve a provider for `model` on behalf of `user_id`. `acp:` models are
/// handled by the ACP backend before this is called and are rejected here.
///
/// # Errors
///
/// Returns `ServerError` on store failure, an `acp:` model, an ambiguous
/// openai selection, a missing key, or when no provider is configured.
pub async fn resolve_for_user(
    state: &AppState,
    user_id: Uuid,
    model: &ModelRecord,
) -> Result<ResolvedProvider, ServerError> {
    let bmid = model.base_model_id.as_deref();

    if bmid.is_some_and(|b| b.starts_with("demo:")) {
        return Ok(ResolvedProvider {
            provider: Arc::new(DemoProvider::new()),
            model: model.id.clone(),
        });
    }
    if bmid.is_some_and(|b| b.starts_with("acp:")) {
        return Err(ServerError::Internal(
            "acp model reached provider resolution; the ACP backend handles it upstream".into(),
        ));
    }
    if bmid.is_some_and(|b| b.starts_with("ollama:")) {
        let upstream = bmid
            .and_then(|b| b.strip_prefix("ollama:"))
            .unwrap_or_default()
            .to_string();
        return resolve_ollama(state, user_id, upstream).await;
    }

    resolve_openai(state, user_id, model).await
}

async fn resolve_ollama(
    state: &AppState,
    user_id: Uuid,
    upstream: String,
) -> Result<ResolvedProvider, ServerError> {
    let connections = state.stores.connections.list_connections(user_id).await?;
    if let Some(conn) = connections.iter().find(|c| c.kind == "ollama") {
        let provider: Arc<dyn Provider> = Arc::new(OllamaProvider::new(
            reqwest::Client::new(),
            conn.url.clone(),
        ));
        return Ok(ResolvedProvider {
            provider,
            model: upstream,
        });
    }
    let provider = state
        .ollama_provider
        .clone()
        .ok_or_else(|| ServerError::Downstream("no ollama provider configured".into()))?;
    Ok(ResolvedProvider {
        provider,
        model: upstream,
    })
}

async fn resolve_openai(
    state: &AppState,
    user_id: Uuid,
    model: &ModelRecord,
) -> Result<ResolvedProvider, ServerError> {
    let connections = state.stores.connections.list_connections(user_id).await?;

    if let Some(cid) = connection_id_from_meta(model) {
        let conn = state
            .stores
            .connections
            .get_connection_owned(cid, user_id)
            .await?
            .ok_or_else(|| ServerError::NotFound("connection not found".into()))?;
        return build_openai(conn, upstream_model(model));
    }

    if let Some((prefix, suffix)) = model
        .base_model_id
        .as_deref()
        .and_then(|b| b.split_once(':'))
    {
        if let Some(conn) = connections
            .iter()
            .find(|c| c.kind == "openai" && config_prefix(c) == Some(prefix))
        {
            return build_openai(conn.clone(), suffix.to_string());
        }
    }

    let openai: Vec<&ConnectionRecord> =
        connections.iter().filter(|c| c.kind == "openai").collect();
    match openai.len() {
        0 => {
            let provider = state
                .openai_provider
                .clone()
                .ok_or_else(|| ServerError::Downstream("no openai provider configured".into()))?;
            Ok(ResolvedProvider {
                provider,
                model: upstream_model(model),
            })
        }
        1 => build_openai(openai[0].clone(), upstream_model(model)),
        _ => Err(ServerError::InvalidRequest(
            "ambiguous provider connection: multiple openai connections and no connection_id/prefix"
                .into(),
        )),
    }
}

/// `model.meta.connection_id` as a UUID, when present and parseable.
fn connection_id_from_meta(model: &ModelRecord) -> Option<Uuid> {
    model
        .meta
        .as_ref()
        .and_then(|m| m.get("connection_id"))
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
}

/// A connection's `config.prefix` (trimmed, non-empty), if set.
fn config_prefix(conn: &ConnectionRecord) -> Option<&str> {
    conn.config
        .as_ref()
        .and_then(|c| c.get("prefix"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Upstream model id: strip a `prefix:` from `base_model_id`, else `model.id`.
fn upstream_model(model: &ModelRecord) -> String {
    match model.base_model_id.as_deref() {
        Some(bmid) => bmid
            .split_once(':')
            .map_or_else(|| model.id.clone(), |(_, s)| s.to_string()),
        None => model.id.clone(),
    }
}

fn build_openai(conn: ConnectionRecord, model: String) -> Result<ResolvedProvider, ServerError> {
    // An empty key means the endpoint needs no credentials (local servers).
    let key = crypto::optional_connection_key(&conn)?.unwrap_or_default();
    let provider: Arc<dyn Provider> =
        Arc::new(OpenAiProvider::new(reqwest::Client::new(), conn.url, key));
    Ok(ResolvedProvider { provider, model })
}
