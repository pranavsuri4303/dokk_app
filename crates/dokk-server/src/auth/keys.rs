//! API key management: creation, listing, and revocation.
//!
//! Sk- keys are REST-only — never accepted on socket.io (rule 2).
//! SHA-256 hashed at rest (vendor `models/users.py:255,464`).
//! Dokk: multiple named keys per user, individual revocation, show-once
//! (raw key returned only at creation time).
//!
//! The `/api/v1/auths/api_keys` CRUD routes are wired in [`crate::app`].

use axum::extract::State;
use axum::Json;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::app::AppState;
use crate::error::ServerError;
use crate::store::ApiKeyRecord;

// ── Request / response types ────────────────────────────────────────────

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
    /// Human-readable hint (first 8 chars of the raw key).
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
    /// Human-readable key hint (first 4 chars after `sk-`).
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

// ── Route handlers ───────────────────────────────────────────────────────

/// `POST /api/v1/auths/api_keys` — create a new API key.
///
/// The caller must be authenticated (bearer token or session cookie).
/// Returns the raw `sk-` key once — it is never stored in plaintext.
pub async fn create_api_key(
    State(state): State<AppState>,
    // TODO(S4): extract user_id from auth middleware.
    Json(body): Json<CreateApiKeyRequest>,
) -> Result<Json<CreateApiKeyResponse>, ServerError> {
    let user_id = extract_dev_user_id()
        .ok_or_else(|| ServerError::Unauthorized("authentication required".into()))?;

    let raw_key = generate_api_key();
    let key_hash = sha256_hex(&raw_key);
    let hint = format!("sk-...{}", &raw_key[3..7]); // Show first 4 chars after "sk-"

    let id = Uuid::now_v7();
    let now = Utc::now();

    let record = ApiKeyRecord {
        id,
        user_id,
        key_hash,
        hint: Some(hint.clone()),
        name: body.name.clone(),
        expires_at: body.expires_at.map(timestamp_to_datetime),
        last_used_at: None,
        revoked_at: None,
        created_at: now,
    };

    state.api_key_store.create_key(record).await?;

    Ok(Json(CreateApiKeyResponse {
        id: id.to_string(),
        key: raw_key,
        hint,
        name: body.name,
        expires_at: body.expires_at,
    }))
}

/// `GET /api/v1/auths/api_keys` — list all non-revoked API keys for the
/// authenticated user.
pub async fn list_api_keys(
    State(state): State<AppState>,
) -> Result<Json<ListApiKeysResponse>, ServerError> {
    let user_id = extract_dev_user_id()
        .ok_or_else(|| ServerError::Unauthorized("authentication required".into()))?;

    let keys = state.api_key_store.list_keys(user_id).await?;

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

/// `DELETE /api/v1/auths/api_keys/{key_id}` — revoke an API key.
pub async fn revoke_api_key(
    State(state): State<AppState>,
    axum::extract::Path(key_id): axum::extract::Path<Uuid>,
) -> Result<Json<serde_json::Value>, ServerError> {
    let _user_id = extract_dev_user_id()
        .ok_or_else(|| ServerError::Unauthorized("authentication required".into()))?;

    // TODO(S4): verify the key (_user_id) owns the key before revoking.
    state.api_key_store.revoke_key(key_id).await?;

    Ok(Json(serde_json::json!({"status": "revoked"})))
}

// ── Helpers ──────────────────────────────────────────────────────────────

/// Generate a new `sk-` prefixed API key (48 chars of base64url after
/// the prefix). Vendor: `models/users.py:961` generates `sk-` + 48 hex.
/// Dokk uses base64url for compactness.
fn generate_api_key() -> String {
    use base64::Engine;

    let bytes: [u8; 36] = rand::random();
    let encoded = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
    format!("sk-{encoded}")
}

/// SHA-256 hex digest (vendor `models/users.py:255,464` uses `hashlib.sha256`).
#[must_use]
fn sha256_hex(input: &str) -> String {
    let digest = Sha256::digest(input.as_bytes());
    let mut s = String::with_capacity(64);
    for b in &digest {
        use std::fmt::Write;
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// Convert a Unix timestamp (seconds) to `DateTime<Utc>`.
fn timestamp_to_datetime(ts: i64) -> chrono::DateTime<Utc> {
    chrono::DateTime::from_timestamp(ts, 0).unwrap_or_else(Utc::now)
}

/// Extract a dev `user_id` from the `X-Dokk-User-Id` header. This is a
/// temporary convenience for S3 testing; S4 replaces it with proper
/// auth middleware (JWT bearer token or session cookie).
fn extract_dev_user_id() -> Option<Uuid> {
    // Stub: S4 will read from request extensions set by auth middleware.
    // For now, this returns None to enforce that S3 API key routes
    // require real auth (they are wired but gated).
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_api_key_has_sk_prefix() {
        let key = generate_api_key();
        assert!(key.starts_with("sk-"), "key must start with sk-: {key}");
        // sk- prefix (3 chars) + 48 chars base64url (36 bytes → 48 chars).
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
        let h1 = sha256_hex("same-input");
        let h2 = sha256_hex("same-input");
        assert_eq!(h1, h2);
    }

    #[test]
    fn sha256_avalanche() {
        let h1 = sha256_hex("input-a");
        let h2 = sha256_hex("input-b");
        assert_ne!(h1, h2);
    }
}
