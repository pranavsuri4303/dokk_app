//! API key management: creation, listing, and revocation.
//!
//! Sk- keys are REST-only — never accepted on socket.io (rule 2).
//! SHA-256 hashed at rest (vendor `models/users.py:255,464`).
//! Dokk: multiple named keys per user, individual revocation, show-once.

use axum::extract::State;
use axum::Json;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::auth::sessions_types::sha256_hex;
use crate::error::ServerError;
use crate::store::ApiKeyRecord;

/// `POST /api/v1/auths/api_keys` request body.
#[derive(Debug, Deserialize)]
pub struct CreateApiKeyRequest {
    /// Human-readable name for the key (e.g. "CLI testing").
    pub name: Option<String>,
    /// Optional expiry timestamp (Unix seconds). `None` = no expiry.
    pub expires_at: Option<i64>,
}

/// `POST /api/v1/auths/api_keys` response. The raw key is returned ONLY
/// at creation time (show-once).
#[derive(Debug, Serialize)]
pub struct CreateApiKeyResponse {
    /// API key id (UUID v7).
    pub id: String,
    /// The raw `sk-` key. Only shown here — never retrievable again.
    pub key: String,
    /// Human-readable hint (first 4 chars after `sk-`).
    pub hint: String,
    /// User-provided name.
    pub name: Option<String>,
    /// Expiry as Unix seconds.
    pub expires_at: Option<i64>,
}

/// `GET /api/v1/auths/api_keys` response — list of keys (no raw values).
#[derive(Debug, Serialize)]
pub struct ListApiKeysResponse {
    /// List of non-revoked API keys for the authenticated user.
    pub keys: Vec<ApiKeyEntry>,
}

/// A single API key entry in the list (raw key NEVER included).
#[derive(Debug, Serialize)]
pub struct ApiKeyEntry {
    /// API key id (UUID v7).
    pub id: String,
    /// Human-readable key hint.
    pub hint: Option<String>,
    /// User-provided name for the key.
    pub name: Option<String>,
    /// Expiry as Unix seconds (`None` = never expires).
    pub expires_at: Option<i64>,
    /// Last-used timestamp as Unix seconds.
    pub last_used_at: Option<i64>,
    /// Creation timestamp as Unix seconds.
    pub created_at: i64,
}

/// `POST /api/v1/auths/api_keys` — create a new API key (auth required).
pub async fn create_api_key(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CreateApiKeyRequest>,
) -> Result<Json<CreateApiKeyResponse>, ServerError> {
    let raw_key = generate_api_key();
    let key_hash = sha256_hex(&raw_key);
    let hint = format!("sk-...{}", &raw_key[3..7]);

    let id = Uuid::now_v7();
    let record = ApiKeyRecord {
        id,
        user_id: auth.user_id,
        key_hash,
        hint: Some(hint.clone()),
        name: body.name.clone(),
        expires_at: body.expires_at.map(timestamp_to_datetime),
        last_used_at: None,
        revoked_at: None,
        created_at: Utc::now(),
    };
    state.stores.api_keys.create_key(record).await?;

    Ok(Json(CreateApiKeyResponse {
        id: id.to_string(),
        key: raw_key,
        hint,
        name: body.name,
        expires_at: body.expires_at,
    }))
}

/// `GET /api/v1/auths/api_keys` — list the caller's non-revoked keys.
pub async fn list_api_keys(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<ListApiKeysResponse>, ServerError> {
    let keys = state.stores.api_keys.list_keys(auth.user_id).await?;
    Ok(Json(ListApiKeysResponse {
        keys: keys
            .into_iter()
            .map(|k| ApiKeyEntry {
                id: k.id.to_string(),
                hint: k.hint,
                name: k.name,
                expires_at: k.expires_at.map(|t| t.timestamp()),
                last_used_at: k.last_used_at.map(|t| t.timestamp()),
                created_at: k.created_at.timestamp(),
            })
            .collect(),
    }))
}

/// `DELETE /api/v1/auths/api_keys/{key_id}` — revoke a key the caller owns.
/// Keys owned by other users are invisible (404, no existence leak).
pub async fn revoke_api_key(
    State(state): State<AppState>,
    auth: AuthUser,
    axum::extract::Path(key_id): axum::extract::Path<Uuid>,
) -> Result<Json<serde_json::Value>, ServerError> {
    let owned = state
        .stores
        .api_keys
        .list_keys(auth.user_id)
        .await?
        .iter()
        .any(|k| k.id == key_id);
    if !owned {
        return Err(ServerError::NotFound("API key not found.".into()));
    }
    state.stores.api_keys.revoke_key(key_id).await?;
    Ok(Json(serde_json::json!({ "status": "revoked" })))
}

/// Generate a new `sk-` prefixed API key (36 random bytes -> 48 base64url
/// chars). Vendor `models/users.py:961` uses `sk-` + 48 hex; Dokk base64url.
fn generate_api_key() -> String {
    use base64::Engine;
    let bytes: [u8; 36] = rand::random();
    let encoded = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
    format!("sk-{encoded}")
}

fn timestamp_to_datetime(ts: i64) -> chrono::DateTime<Utc> {
    chrono::DateTime::from_timestamp(ts, 0).unwrap_or_else(Utc::now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_api_key_has_sk_prefix() {
        let key = generate_api_key();
        assert!(key.starts_with("sk-"), "key must start with sk-: {key}");
        assert_eq!(key.len(), 51, "key must be 3 + 48 chars");
    }

    #[test]
    fn sha256_output_is_64_hex_chars() {
        let hash = sha256_hex("test");
        assert_eq!(hash.len(), 64);
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn sha256_is_deterministic() {
        assert_eq!(sha256_hex("same-input"), sha256_hex("same-input"));
    }

    #[test]
    fn sha256_avalanche() {
        assert_ne!(sha256_hex("input-a"), sha256_hex("input-b"));
    }
}
