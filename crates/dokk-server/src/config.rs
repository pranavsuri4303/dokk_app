//! Typed server configuration from environment variables.
//!
//! Required: `DOKK_DATABASE_URL`, `DOKK_JWT_SECRET` (auth routes are always
//! enabled, so a signing secret is mandatory at startup).
//! Optional: `DOKK_BIND`, `DOKK_DEFAULT_USER_ROLE`, `DOKK_ENABLE_SIGNUP`,
//! `DOKK_ENV_FILE`, `RUST_LOG`.

use std::env;

use base64::{engine::general_purpose::STANDARD, Engine as _};

/// Resolved server configuration.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Postgres connection URL.
    pub database_url: String,
    /// Bind address for the HTTP listener.
    pub bind: String,
    /// HS256 JWT signing secret (>= 32 chars). Required for auth routes.
    pub jwt_secret: String,
    /// Role assigned to new signups (admin / user / pending).
    pub default_user_role: String,
    /// Whether signup is enabled at startup (first user always allowed).
    pub enable_signup: bool,
    /// Path to the .env file; when set, its permissions are enforced (0600).
    pub env_file_path: Option<String>,
    /// OpenAI-compatible base URL.
    pub openai_base_url: Option<String>,
    /// OpenAI-compatible API key.
    pub openai_api_key: Option<String>,
    /// Ollama base URL (defaults to `http://localhost:11434`).
    pub ollama_base_url: String,
}

/// Read [`ServerConfig`] from environment variables.
///
/// # Errors
///
/// Returns `Err` when `DOKK_DATABASE_URL` is missing/empty, `DOKK_JWT_SECRET`
/// is missing/empty/too short, or `DOKK_DEFAULT_USER_ROLE` is invalid.
pub fn from_env() -> Result<ServerConfig, String> {
    let database_url =
        env::var("DOKK_DATABASE_URL").map_err(|_| "DOKK_DATABASE_URL is required".to_string())?;
    if database_url.is_empty() {
        return Err("DOKK_DATABASE_URL must not be empty".to_string());
    }
    let bind = env::var("DOKK_BIND").unwrap_or_else(|_| "127.0.0.1:18080".to_string());

    let jwt_secret = env::var("DOKK_JWT_SECRET").unwrap_or_default();
    if jwt_secret.is_empty() {
        return Err(
            "DOKK_JWT_SECRET is required: auth routes are enabled. Set a secret of at least 32 characters."
                .to_string(),
        );
    }
    if jwt_secret.len() < 32 {
        return Err("DOKK_JWT_SECRET must be at least 32 characters.".to_string());
    }

    let default_user_role =
        env::var("DOKK_DEFAULT_USER_ROLE").unwrap_or_else(|_| "pending".to_string());
    if !matches!(default_user_role.as_str(), "admin" | "user" | "pending") {
        return Err(format!(
            "DOKK_DEFAULT_USER_ROLE must be admin, user, or pending (got '{default_user_role}')"
        ));
    }

    let enable_signup = env::var("DOKK_ENABLE_SIGNUP")
        .map_or(true, |v| !matches!(v.as_str(), "false" | "0" | "no"));

    let env_file_path = env::var("DOKK_ENV_FILE").ok().filter(|p| !p.is_empty());
    if let Some(path) = env_file_path.as_deref() {
        enforce_env_file_permissions(path)?;
    }

    let openai_base_url = env::var("DOKK_OPENAI_BASE_URL").ok();
    let openai_api_key = env::var("DOKK_OPENAI_API_KEY").ok();
    let ollama_base_url =
        env::var("DOKK_OLLAMA_BASE_URL").unwrap_or_else(|_| "http://localhost:11434".to_string());

    Ok(ServerConfig {
        database_url,
        bind,
        jwt_secret,
        default_user_role,
        enable_signup,
        env_file_path,
        openai_base_url,
        openai_api_key,
        ollama_base_url,
    })
}

/// Refuse to start when a configured env file is group/world-readable (0600).
#[cfg(unix)]
fn enforce_env_file_permissions(path: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("DOKK_ENV_FILE '{path}' is not accessible: {e}"))?;
    if !meta.is_file() {
        return Err(format!("DOKK_ENV_FILE '{path}' is not a regular file"));
    }
    let mode = meta.permissions().mode() & 0o777;
    if mode & 0o077 != 0 {
        return Err(format!(
            "DOKK_ENV_FILE '{path}' has mode {mode:04o}; secrets require 0600 (chmod 600 {path})"
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
fn enforce_env_file_permissions(_path: &str) -> Result<(), String> {
    Ok(())
}

/// Read `DOKK_ENCRYPTION_KEY` (base64 of exactly 32 bytes) used to encrypt
/// per-user provider keys at rest. `Ok(None)` when the variable is unset or
/// empty; `Err` when it is set but not valid base64 or not 32 bytes.
///
/// # Errors
///
/// Returns an error message when the variable is set but malformed.
pub fn encryption_key() -> Result<Option<[u8; 32]>, String> {
    let raw = env::var("DOKK_ENCRYPTION_KEY")
        .ok()
        .filter(|v| !v.is_empty());
    parse_encryption_key(raw.as_deref())
}

/// Parse a candidate `DOKK_ENCRYPTION_KEY` value (pure, so it is unit-testable
/// without mutating process env).
///
/// # Errors
///
/// Returns an error message when `value` is non-empty but not valid base64 or
/// does not decode to exactly 32 bytes.
pub fn parse_encryption_key(value: Option<&str>) -> Result<Option<[u8; 32]>, String> {
    let Some(value) = value.map(str::trim) else {
        return Ok(None);
    };
    if value.is_empty() {
        return Ok(None);
    }
    let bytes = STANDARD
        .decode(value)
        .map_err(|_| "DOKK_ENCRYPTION_KEY must be base64 of exactly 32 bytes".to_string())?;
    let decoded_len = bytes.len();
    let key: [u8; 32] = bytes.try_into().map_err(|_| {
        format!("DOKK_ENCRYPTION_KEY must decode to exactly 32 bytes (got {decoded_len})")
    })?;
    Ok(Some(key))
}

/// Initialise the `tracing-subscriber` with the `RUST_LOG` env-var filter.
pub fn init_tracing() {
    use tracing_subscriber::EnvFilter;
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .try_init()
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "test-secret-key-for-jwt-encoding-at-least-256-bits-long!!";

    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn with_env<F: FnOnce()>(vars: &[(&str, Option<&str>)], f: F) {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let keys = [
            "DOKK_DATABASE_URL",
            "DOKK_BIND",
            "DOKK_JWT_SECRET",
            "DOKK_DEFAULT_USER_ROLE",
            "DOKK_ENABLE_SIGNUP",
            "DOKK_ENV_FILE",
        ];
        let saved: Vec<_> = keys.iter().map(|k| (*k, env::var(k).ok())).collect();
        for k in &keys {
            env::remove_var(k);
        }
        for (k, v) in vars {
            if let Some(v) = v {
                env::set_var(k, v);
            }
        }
        f();
        for (k, v) in saved {
            match v {
                Some(v) => env::set_var(k, v),
                None => env::remove_var(k),
            }
        }
    }

    #[test]
    fn missing_database_url_is_error() {
        with_env(&[("DOKK_JWT_SECRET", Some(SECRET))], || {
            assert!(from_env().is_err());
        });
    }

    #[test]
    fn empty_database_url_is_error() {
        with_env(
            &[
                ("DOKK_DATABASE_URL", Some("")),
                ("DOKK_JWT_SECRET", Some(SECRET)),
            ],
            || assert!(from_env().is_err()),
        );
    }

    #[test]
    fn missing_jwt_secret_is_error() {
        with_env(
            &[("DOKK_DATABASE_URL", Some("postgres://localhost/dokk"))],
            || {
                let err = from_env().unwrap_err();
                assert!(err.contains("DOKK_JWT_SECRET"), "{err}");
            },
        );
    }

    #[test]
    fn short_jwt_secret_is_error() {
        with_env(
            &[
                ("DOKK_DATABASE_URL", Some("postgres://localhost/dokk")),
                ("DOKK_JWT_SECRET", Some("too-short")),
            ],
            || assert!(from_env().is_err()),
        );
    }

    #[test]
    fn defaults_when_optional_absent() {
        with_env(
            &[
                ("DOKK_DATABASE_URL", Some("postgres://localhost/dokk")),
                ("DOKK_JWT_SECRET", Some(SECRET)),
            ],
            || {
                let cfg = from_env().expect("config parses");
                assert_eq!(cfg.bind, "127.0.0.1:18080");
                assert_eq!(cfg.default_user_role, "pending");
                assert!(cfg.enable_signup);
            },
        );
    }

    #[test]
    fn custom_bind_and_role_and_signup() {
        with_env(
            &[
                ("DOKK_DATABASE_URL", Some("postgres://localhost/dokk")),
                ("DOKK_JWT_SECRET", Some(SECRET)),
                ("DOKK_BIND", Some("0.0.0.0:9999")),
                ("DOKK_DEFAULT_USER_ROLE", Some("user")),
                ("DOKK_ENABLE_SIGNUP", Some("false")),
            ],
            || {
                let cfg = from_env().expect("config parses");
                assert_eq!(cfg.bind, "0.0.0.0:9999");
                assert_eq!(cfg.default_user_role, "user");
                assert!(!cfg.enable_signup);
            },
        );
    }

    #[test]
    fn invalid_role_is_error() {
        with_env(
            &[
                ("DOKK_DATABASE_URL", Some("postgres://localhost/dokk")),
                ("DOKK_JWT_SECRET", Some(SECRET)),
                ("DOKK_DEFAULT_USER_ROLE", Some("superuser")),
            ],
            || assert!(from_env().is_err()),
        );
    }

    #[test]
    fn parse_encryption_key_unset_is_none() {
        assert_eq!(parse_encryption_key(None).unwrap(), None);
        assert_eq!(parse_encryption_key(Some("")).unwrap(), None);
        assert_eq!(parse_encryption_key(Some("   ")).unwrap(), None);
    }

    #[test]
    fn parse_encryption_key_valid_32_bytes() {
        let key = parse_encryption_key(Some("AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8="))
            .unwrap()
            .unwrap();
        assert_eq!(key.to_vec(), (0u8..32).collect::<Vec<u8>>());
    }

    #[test]
    fn parse_encryption_key_invalid_base64() {
        assert!(parse_encryption_key(Some("not-base64!!!")).is_err());
    }

    #[test]
    fn parse_encryption_key_wrong_length() {
        let err = parse_encryption_key(Some("AAECAwQFBgc=")).unwrap_err();
        assert!(err.contains("32 bytes"), "{err}");
    }

    #[test]
    fn tracing_init_is_idempotent() {
        init_tracing();
        init_tracing();
    }

    #[cfg(unix)]
    #[test]
    fn env_file_world_readable_is_rejected() {
        use std::os::unix::fs::PermissionsExt;
        let path = std::env::temp_dir().join(format!("dokk-env-0644-{}", std::process::id()));
        std::fs::write(&path, "DOKK_JWT_SECRET=x").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        with_env(
            &[
                ("DOKK_DATABASE_URL", Some("postgres://localhost/dokk")),
                ("DOKK_JWT_SECRET", Some(SECRET)),
                ("DOKK_ENV_FILE", Some(path.to_str().unwrap())),
            ],
            || {
                let err = from_env().unwrap_err();
                assert!(err.contains("0600"), "{err}");
            },
        );
        let _ = std::fs::remove_file(&path);
    }

    #[cfg(unix)]
    #[test]
    fn env_file_0600_is_accepted() {
        use std::os::unix::fs::PermissionsExt;
        let path = std::env::temp_dir().join(format!("dokk-env-0600-{}", std::process::id()));
        std::fs::write(&path, "DOKK_JWT_SECRET=x").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        with_env(
            &[
                ("DOKK_DATABASE_URL", Some("postgres://localhost/dokk")),
                ("DOKK_JWT_SECRET", Some(SECRET)),
                ("DOKK_ENV_FILE", Some(path.to_str().unwrap())),
            ],
            || {
                from_env().expect("0600 env file accepted");
            },
        );
        let _ = std::fs::remove_file(&path);
    }
}
