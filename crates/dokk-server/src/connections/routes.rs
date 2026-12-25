#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use axum::extract::{Path, State};
use axum::response::Json;
use chrono::Utc;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::auth::sessions_types::sha256_hex;
use crate::error::ServerError;
use crate::store::ConnectionRecord;

use super::types::{
    ConnectionResponse, CreateConnectionRequest, UpdateConnectionRequest, CONNECTION_KINDS,
};

fn validate_kind(kind: &str) -> Result<(), ServerError> {
    if CONNECTION_KINDS.contains(&kind) {
        Ok(())
    } else {
        Err(ServerError::InvalidRequest(format!(
            "invalid connection kind: {kind}"
        )))
    }
}

fn validate_url(url: &str) -> Result<String, ServerError> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(ServerError::InvalidRequest(
            "connection url required".into(),
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_config(
    config: Option<serde_json::Value>,
) -> Result<Option<serde_json::Value>, ServerError> {
    match config {
        Some(v) if !v.is_object() => Err(ServerError::InvalidRequest(
            "connection config must be a JSON object".into(),
        )),
        other => Ok(other),
    }
}

/// Empty or whitespace-only key = no key; otherwise SHA-256 hex.
fn hash_key(key: Option<String>) -> Option<String> {
    key.map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
        .map(|k| sha256_hex(&k))
}

pub async fn list_connections(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<ConnectionResponse>>, ServerError> {
    let rows = state
        .stores
        .connections
        .list_connections(auth.user_id)
        .await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

pub async fn create_connection(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CreateConnectionRequest>,
) -> Result<Json<ConnectionResponse>, ServerError> {
    validate_kind(&body.kind)?;
    let url = validate_url(&body.url)?;
    let config = validate_config(body.config)?;
    let unique = state
        .stores
        .connections
        .check_connection_unique(auth.user_id, &body.kind, &url, None)
        .await?;
    if !unique {
        return Err(ServerError::Conflict("connection already exists".into()));
    }
    let now = Utc::now();
    let record = ConnectionRecord {
        id: Uuid::now_v7(),
        user_id: auth.user_id,
        kind: body.kind,
        url,
        key_hash: hash_key(body.key),
        config,
        created_at: now,
        updated_at: now,
    };
    let created = state.stores.connections.create_connection(record).await?;
    Ok(Json(created.into()))
}

pub async fn get_connection(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ConnectionResponse>, ServerError> {
    let record = state
        .stores
        .connections
        .get_connection_owned(id, auth.user_id)
        .await?
        .ok_or_else(|| ServerError::NotFound("connection not found".into()))?;
    Ok(Json(record.into()))
}

pub async fn update_connection(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateConnectionRequest>,
) -> Result<Json<ConnectionResponse>, ServerError> {
    let existing = state
        .stores
        .connections
        .get_connection_owned(id, auth.user_id)
        .await?
        .ok_or_else(|| ServerError::NotFound("connection not found".into()))?;

    let url = match body.url {
        Some(u) => validate_url(&u)?,
        None => existing.url.clone(),
    };
    if url != existing.url {
        let unique = state
            .stores
            .connections
            .check_connection_unique(auth.user_id, &existing.kind, &url, Some(id))
            .await?;
        if !unique {
            return Err(ServerError::Conflict("connection already exists".into()));
        }
    }
    let config = match body.config {
        Some(c) => validate_config(Some(c))?,
        None => existing.config.clone(),
    };
    let key_hash = match body.key {
        Some(k) => hash_key(Some(k)),
        None => existing.key_hash.clone(),
    };

    let updated = ConnectionRecord {
        url,
        key_hash,
        config,
        updated_at: Utc::now(),
        ..existing
    };
    let saved = state.stores.connections.update_connection(updated).await?;
    Ok(Json(saved.into()))
}

pub async fn delete_connection(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<bool>, ServerError> {
    let deleted = state
        .stores
        .connections
        .delete_connection(id, auth.user_id)
        .await?;
    if !deleted {
        return Err(ServerError::NotFound("connection not found".into()));
    }
    Ok(Json(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_kind_accepts_contract_kinds() {
        for kind in CONNECTION_KINDS {
            assert!(validate_kind(kind).is_ok());
        }
        assert!(validate_kind("anthropic").is_err());
        assert!(validate_kind("OpenAI").is_err());
    }

    #[test]
    fn validate_url_trims_and_rejects_empty() {
        assert_eq!(validate_url("  http://x  ").unwrap(), "http://x");
        assert!(validate_url("   ").is_err());
        assert!(validate_url("").is_err());
    }

    #[test]
    fn validate_config_requires_object() {
        assert!(validate_config(Some(serde_json::json!({"a": 1}))).is_ok());
        assert!(validate_config(None).is_ok());
        assert!(validate_config(Some(serde_json::json!("nope"))).is_err());
        assert!(validate_config(Some(serde_json::json!([1, 2]))).is_err());
    }

    #[test]
    fn hash_key_hashes_and_clears() {
        assert_eq!(hash_key(None), None);
        assert_eq!(hash_key(Some("  ".into())), None);
        let hash = hash_key(Some("  secret  ".into())).unwrap();
        assert_eq!(hash, sha256_hex("secret"));
        assert_ne!(hash, "secret");
        assert_eq!(hash.len(), 64);
    }
}
