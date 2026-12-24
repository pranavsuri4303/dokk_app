//! Typed server configuration from environment variables.
//!
//! # Required
//!
//! - `DOKK_DATABASE_URL` — Postgres connection string (e.g.
//!   `postgres://user:pass@localhost:5432/dokk`)
//!
//! # Optional
//!
//! - `DOKK_BIND` — listen address (default `127.0.0.1:18080`)
//! - `RUST_LOG` — tracing filter (honoured by [`init_tracing`] regardless of
//!   whether `DOKK_` config is used)

use std::env;

/// Resolved server configuration.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Postgres connection URL.
    pub database_url: String,
    /// Bind address for the HTTP listener.
    pub bind: String,
    /// HS256 JWT signing secret (base64-encoded). Required only when the
    /// auth routes are enabled; missing when unused is not an error at
    /// startup but will cause auth to fail with a clear log message.
    pub jwt_secret: String,
    /// Path to the .env file for secret-material checks (0600
    /// enforcement). Informational only — the OS enforces permissions.
    pub env_file_path: Option<String>,
}

/// Read [`ServerConfig`] from environment variables.
///
/// # Errors
///
/// Returns `Err` when `DOKK_DATABASE_URL` is empty or missing.
pub fn from_env() -> Result<ServerConfig, String> {
    let database_url =
        env::var("DOKK_DATABASE_URL").map_err(|_| "DOKK_DATABASE_URL is required".to_string())?;
    if database_url.is_empty() {
        return Err("DOKK_DATABASE_URL must not be empty".to_string());
    }
    let bind = env::var("DOKK_BIND").unwrap_or_else(|_| "127.0.0.1:18080".to_string());
    let jwt_secret = env::var("DOKK_JWT_SECRET").unwrap_or_else(|_| String::new());
    let env_file_path = env::var("DOKK_ENV_FILE").ok();
    Ok(ServerConfig {
        database_url,
        bind,
        jwt_secret,
        env_file_path,
    })
}

/// Initialise the `tracing-subscriber` with the `RUST_LOG` env-var filter.
///
/// Safe to call more than once (subsequent calls are ignored by
/// `try_init`). Panics if the first initialisation fails for a reason other
/// than a pre-existing global subscriber.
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

    #[test]
    fn missing_database_url_is_error() {
        // Safety: remove the var for this test only.
        let saved = env::var("DOKK_DATABASE_URL").ok();
        env::remove_var("DOKK_DATABASE_URL");
        let result = from_env();
        if let Some(val) = saved {
            env::set_var("DOKK_DATABASE_URL", val);
        }
        assert!(result.is_err(), "expected error without DOKK_DATABASE_URL");
    }

    #[test]
    fn empty_database_url_is_error() {
        let saved = env::var("DOKK_DATABASE_URL").ok();
        env::set_var("DOKK_DATABASE_URL", "");
        let result = from_env();
        if let Some(val) = saved {
            env::set_var("DOKK_DATABASE_URL", val);
        } else {
            env::remove_var("DOKK_DATABASE_URL");
        }
        assert!(
            result.is_err(),
            "expected error with empty DOKK_DATABASE_URL"
        );
    }

    #[test]
    fn default_bind_when_absent() {
        let saved_db = env::var("DOKK_DATABASE_URL").ok();
        let saved_bind = env::var("DOKK_BIND").ok();
        env::set_var("DOKK_DATABASE_URL", "postgres://localhost/dokk");
        env::remove_var("DOKK_BIND");
        let cfg = from_env().expect("config should parse");
        assert_eq!(cfg.bind, "127.0.0.1:18080");
        if let Some(val) = saved_db {
            env::set_var("DOKK_DATABASE_URL", val);
        } else {
            env::remove_var("DOKK_DATABASE_URL");
        }
        if let Some(val) = saved_bind {
            env::set_var("DOKK_BIND", val);
        }
    }

    #[test]
    fn custom_bind_is_honoured() {
        let saved_db = env::var("DOKK_DATABASE_URL").ok();
        let saved_bind = env::var("DOKK_BIND").ok();
        env::set_var("DOKK_DATABASE_URL", "postgres://localhost/dokk");
        env::set_var("DOKK_BIND", "0.0.0.0:9999");
        let cfg = from_env().expect("config should parse");
        assert_eq!(cfg.bind, "0.0.0.0:9999");
        if let Some(val) = saved_db {
            env::set_var("DOKK_DATABASE_URL", val);
        } else {
            env::remove_var("DOKK_DATABASE_URL");
        }
        if let Some(val) = saved_bind {
            env::set_var("DOKK_BIND", val);
        }
    }

    #[test]
    fn tracing_init_is_idempotent() {
        init_tracing();
        init_tracing(); // second call must not panic
    }
}
