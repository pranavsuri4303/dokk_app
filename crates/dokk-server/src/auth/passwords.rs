//! Password hashing (argon2id) and verification (bcrypt + argon2).
//! Vendor: `utils/auth.py:174-221`. CWE-208 timing mitigation from
//! `models/auths.py:368-388`.

use std::sync::LazyLock;

/// Placeholder hash for CWE-208 timing mitigation when email is
/// unknown. Vendor: `models/auths.py:24`.
static PLACEHOLDER_HASH: LazyLock<String> =
    LazyLock::new(|| "$2b$12$C8gZEAoMcuor/vGrHZReWe7UuT.ChnmV6eAfp8.qZJj5ZUxJbUeXy".to_string());

/// Max bcrypt input length. Vendor: `utils/auth.py:51` — 72 bytes.
const BCRYPT_MAX_BYTES: usize = 72;

/// Hash `password` with argon2id. Vendor: `utils/auth.py:174-186`.
///
/// # Errors
///
/// Returns `Err` when the argon2 hashing operation fails (extremely rare).
pub fn hash_password(password: &str) -> Result<String, argon2::password_hash::Error> {
    use argon2::{password_hash::PasswordHasher, Argon2};

    let argon2 = Argon2::default();
    Ok(argon2.hash_password(password.as_bytes())?.to_string())
}

/// Verify `plain_password` against `hashed_password`.
///
/// Algorithm detected from hash prefix (vendor `utils/auth.py:200-221`):
/// `$argon2*` → argon2; anything else → bcrypt.
#[must_use]
pub fn verify_password(plain_password: &str, hashed_password: &str) -> bool {
    if hashed_password.is_empty() {
        return false;
    }

    if hashed_password.starts_with("$argon2") {
        return verify_argon2(plain_password, hashed_password);
    }

    verify_bcrypt(plain_password, hashed_password)
}

/// Bcrypt verification (truncated to [`BCRYPT_MAX_BYTES`] bytes,
/// vendor `utils/auth.py:214`). Returns `false` on any error.
#[must_use]
pub fn verify_bcrypt(plain_password: &str, hashed_password: &str) -> bool {
    let truncated = if plain_password.len() > BCRYPT_MAX_BYTES {
        &plain_password.as_bytes()[..BCRYPT_MAX_BYTES]
    } else {
        plain_password.as_bytes()
    };

    bcrypt::verify(truncated, hashed_password).unwrap_or(false)
}

/// Argon2 verification — auto-detects argon2id/i/d.
#[must_use]
fn verify_argon2(plain_password: &str, hashed_password: &str) -> bool {
    use argon2::{password_hash::PasswordVerifier, Argon2};

    Argon2::default()
        .verify_password(plain_password.as_bytes(), hashed_password)
        .is_ok()
}

/// Dummy bcrypt verify for CWE-208 timing mitigation. Vendor:
/// `models/auths.py:378,384`.
pub fn dummy_verify() {
    let _ = verify_bcrypt("", &PLACEHOLDER_HASH);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_bcrypt_standard() {
        let hash =
            bcrypt::hash("test-password", bcrypt::DEFAULT_COST).expect("bcrypt hash should work");
        assert!(verify_password("test-password", &hash));
        assert!(!verify_password("wrong-password", &hash));
    }

    #[test]
    fn verify_placeholder_hash_always_fails() {
        assert!(!verify_password("", &PLACEHOLDER_HASH));
        assert!(!verify_password("anything", &PLACEHOLDER_HASH));
    }

    #[test]
    fn verify_empty_hash_is_false() {
        assert!(!verify_password("anything", ""));
    }

    #[test]
    fn hash_and_verify_argon2id() {
        let hash = hash_password("my-password").expect("hash_password");
        assert!(hash.starts_with("$argon2id"), "expected argon2id: {hash}");
        assert!(verify_password("my-password", &hash));
        assert!(!verify_password("wrong", &hash));
    }

    #[test]
    fn argon2id_different_salts() {
        let h1 = hash_password("same").unwrap();
        let h2 = hash_password("same").unwrap();
        assert_ne!(h1, h2, "different salts must produce different hashes");
        assert!(verify_password("same", &h1));
        assert!(verify_password("same", &h2));
    }

    #[test]
    fn bcrypt_truncation_to_72_bytes() {
        let long = "a".repeat(100);
        let truncated = &long[..72];
        let hash = bcrypt::hash(truncated, bcrypt::DEFAULT_COST).unwrap();
        assert!(verify_password(&long, &hash));
    }

    #[test]
    fn dummy_verify_does_not_panic() {
        dummy_verify();
        dummy_verify();
    }
}
