//! AES-256-GCM encryption for per-user provider keys (connections domain).
//! Ciphertext format `v1:<base64(nonce || ciphertext || tag)>`; AAD binds the
//! value to one connection (`dokk:connection:<id>`) so a ciphertext cannot be
//! replayed against a different connection. The key is `DOKK_ENCRYPTION_KEY`.
#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]

use base64::{engine::general_purpose::STANDARD, Engine as _};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, MAX_TAG_LEN, NONCE_LEN};
use ring::rand::{SecureRandom, SystemRandom};
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::ConnectionRecord;

const VERSION_PREFIX: &str = "v1:";

/// Additional authenticated data for a connection id (stable across edits).
#[must_use]
pub fn connection_aad(id: Uuid) -> Vec<u8> {
    format!("dokk:connection:{id}").into_bytes()
}

/// Encrypt `plaintext` under `key` with `aad`, returning `v1:<base64(...)>`.
///
/// # Errors
///
/// Returns an error string on key, nonce, or seal failure.
pub fn encrypt(key: &[u8; 32], aad: &[u8], plaintext: &[u8]) -> Result<String, String> {
    let unbound =
        UnboundKey::new(&AES_256_GCM, key).map_err(|_| "invalid encryption key".to_string())?;
    let sealing = LessSafeKey::new(unbound);
    let mut nonce_bytes = [0u8; NONCE_LEN];
    SystemRandom::new()
        .fill(&mut nonce_bytes)
        .map_err(|_| "failed to sample nonce".to_string())?;
    let mut in_out = plaintext.to_vec();
    sealing
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce_bytes),
            Aad::from(aad),
            &mut in_out,
        )
        .map_err(|_| "encryption failed".to_string())?;
    let mut combined = Vec::with_capacity(NONCE_LEN + in_out.len());
    combined.extend_from_slice(&nonce_bytes);
    combined.extend_from_slice(&in_out);
    Ok(format!("{VERSION_PREFIX}{}", STANDARD.encode(combined)))
}

/// Decrypt a `v1:<base64(...)>` ciphertext under `key` with `aad`.
///
/// # Errors
///
/// Returns an error string on version/base64/length/key/AAD/tag failure.
pub fn decrypt(key: &[u8; 32], aad: &[u8], ciphertext: &str) -> Result<Vec<u8>, String> {
    let payload = ciphertext
        .strip_prefix(VERSION_PREFIX)
        .ok_or_else(|| "unsupported ciphertext version (expected v1:)".to_string())?;
    let combined = STANDARD
        .decode(payload)
        .map_err(|_| "ciphertext is not valid base64".to_string())?;
    if combined.len() < NONCE_LEN + MAX_TAG_LEN {
        return Err("ciphertext too short".to_string());
    }
    let (nonce_bytes, sealed) = combined.split_at(NONCE_LEN);
    let nonce_bytes: [u8; NONCE_LEN] = nonce_bytes
        .try_into()
        .map_err(|_| "bad nonce length".to_string())?;
    let unbound =
        UnboundKey::new(&AES_256_GCM, key).map_err(|_| "invalid encryption key".to_string())?;
    let opening = LessSafeKey::new(unbound);
    let mut in_out = sealed.to_vec();
    let plaintext = opening
        .open_in_place(
            Nonce::assume_unique_for_key(nonce_bytes),
            Aad::from(aad),
            &mut in_out,
        )
        .map_err(|_| "decryption failed (wrong key, AAD, or tampered data)".to_string())?;
    Ok(plaintext.to_vec())
}

/// Decrypt a connection's stored key using the configured encryption key.
///
/// # Errors
///
/// Returns `ServerError` when no ciphertext is stored, the encryption key is
/// missing/invalid, or decryption fails.
pub fn decrypt_connection_key(connection: &ConnectionRecord) -> Result<String, ServerError> {
    optional_connection_key(connection)?
        .ok_or_else(|| ServerError::InvalidRequest("connection has no API key".into()))
}

/// Decrypt a connection's stored key, or `None` when the user stored no key.
/// Keyless OpenAI-compatible servers (LM Studio, llama.cpp, vLLM) are valid, so
/// callers that can operate without a key use this instead of the required
/// variant.
///
/// # Errors
///
/// Returns `ServerError` when a ciphertext is stored but the encryption key is
/// missing/invalid or decryption fails.
pub fn optional_connection_key(
    connection: &ConnectionRecord,
) -> Result<Option<String>, ServerError> {
    let Some(ciphertext) = connection.key_ciphertext.as_deref() else {
        return Ok(None);
    };
    let encryption_key = crate::config::encryption_key()
        .map_err(|e| ServerError::Internal(format!("DOKK_ENCRYPTION_KEY invalid: {e}")))?;
    let Some(encryption_key) = encryption_key else {
        return Err(ServerError::Internal(
            "DOKK_ENCRYPTION_KEY is not set".into(),
        ));
    };
    let aad = connection_aad(connection.id);
    let plaintext = decrypt(&encryption_key, &aad, ciphertext)
        .map_err(|e| ServerError::Internal(format!("failed to decrypt connection key: {e}")))?;
    String::from_utf8(plaintext)
        .map(Some)
        .map_err(|_| ServerError::Internal("stored connection key is not valid UTF-8".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; 32] = [7u8; 32];
    const OTHER: [u8; 32] = [9u8; 32];

    #[test]
    fn roundtrip() {
        let id = Uuid::now_v7();
        let aad = connection_aad(id);
        let ct = encrypt(&KEY, &aad, b"sk-secret-value").unwrap();
        assert!(ct.starts_with("v1:"));
        let pt = decrypt(&KEY, &aad, &ct).unwrap();
        assert_eq!(pt, b"sk-secret-value");
    }

    #[test]
    fn wrong_key_fails() {
        let id = Uuid::now_v7();
        let aad = connection_aad(id);
        let ct = encrypt(&KEY, &aad, b"secret").unwrap();
        assert!(decrypt(&OTHER, &aad, &ct).is_err());
    }

    #[test]
    fn wrong_aad_fails() {
        let ct = encrypt(&KEY, &connection_aad(Uuid::now_v7()), b"secret").unwrap();
        let other_aad = connection_aad(Uuid::now_v7());
        assert!(decrypt(&KEY, &other_aad, &ct).is_err());
    }

    #[test]
    fn tampered_ciphertext_fails() {
        let aad = connection_aad(Uuid::now_v7());
        let ct = encrypt(&KEY, &aad, b"secret").unwrap();
        let mut bytes = STANDARD.decode(ct.strip_prefix("v1:").unwrap()).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xff;
        let tampered = format!("v1:{}", STANDARD.encode(bytes));
        assert!(decrypt(&KEY, &aad, &tampered).is_err());
    }

    #[test]
    fn legacy_and_missing_handling() {
        let aad = connection_aad(Uuid::now_v7());
        assert!(decrypt(&KEY, &aad, "legacy-format").is_err());
        assert!(decrypt(&KEY, &aad, "").is_err());
        assert!(decrypt(&KEY, &aad, "v1:not-base64!!!").is_err());
        assert!(decrypt(&KEY, &aad, "v1:AAAA").is_err());
    }
}
