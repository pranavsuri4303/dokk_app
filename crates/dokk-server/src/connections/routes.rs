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

use super::crypto;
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

/// Trim and drop empty/whitespace-only keys.
fn trim_key(key: Option<String>) -> Option<String> {
    key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty())
}

/// Masked tail for a key: `••••<last 4 chars>` when longer than 4 chars,
/// otherwise just `••••` (never the full key).
fn key_hint(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() > 4 {
        format!(
            "••••{}",
            chars[chars.len() - 4..].iter().collect::<String>()
        )
    } else {
        "••••".to_string()
    }
}

/// Encrypt a plaintext key for a connection id, returning (ciphertext, hint).
/// Requires `DOKK_ENCRYPTION_KEY`; refuses to store plaintext when it is absent.
fn seal_key(connection_id: Uuid, plaintext: &str) -> Result<(String, String), ServerError> {
    let encryption_key = crate::config::encryption_key()
        .map_err(|e| ServerError::Internal(format!("DOKK_ENCRYPTION_KEY invalid: {e}")))?;
    let Some(encryption_key) = encryption_key else {
        return Err(ServerError::Internal(
            "DOKK_ENCRYPTION_KEY is not set; refusing to store a plaintext connection key".into(),
        ));
    };
    let aad = crypto::connection_aad(connection_id);
    let ciphertext = crypto::encrypt(&encryption_key, &aad, plaintext.as_bytes())
        .map_err(|e| ServerError::Internal(format!("failed to encrypt connection key: {e}")))?;
    Ok((ciphertext, key_hint(plaintext)))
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
    let id = Uuid::now_v7();
    let (key_hash, key_ciphertext, key_hint) = match trim_key(body.key) {
        Some(plaintext) => {
            let (ciphertext, hint) = seal_key(id, &plaintext)?;
            (Some(sha256_hex(&plaintext)), Some(ciphertext), Some(hint))
        }
        None => (None, None, None),
    };
    let record = ConnectionRecord {
        id,
        user_id: auth.user_id,
        kind: body.kind,
        url,
        key_hash,
        key_ciphertext,
        key_hint,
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
    let (key_hash, key_ciphertext, key_hint) = match body.key {
        Some(k) => {
            let trimmed = k.trim().to_string();
            if trimmed.is_empty() {
                (None, None, None)
            } else {
                let (ciphertext, hint) = seal_key(id, &trimmed)?;
                (Some(sha256_hex(&trimmed)), Some(ciphertext), Some(hint))
            }
        }
        None => (
            existing.key_hash.clone(),
            existing.key_ciphertext.clone(),
            existing.key_hint.clone(),
        ),
    };

    let updated = ConnectionRecord {
        url,
        key_hash,
        key_ciphertext,
        key_hint,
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
    fn trim_key_trims_and_clears() {
        assert_eq!(trim_key(None), None);
        assert_eq!(trim_key(Some("  ".into())), None);
        assert_eq!(
            trim_key(Some("  secret  ".into())).as_deref(),
            Some("secret")
        );
    }

    #[test]
    fn key_hint_never_reveals_full_key() {
        assert_eq!(key_hint("sk-test-secret-value"), "••••alue");
        assert_eq!(key_hint("abcd"), "••••");
        assert_eq!(key_hint("abc"), "••••");
    }
}
