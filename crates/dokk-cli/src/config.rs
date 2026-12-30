//! Credential persistence for the `dokk` CLI.
//!
//! File: `$DOKK_CONFIG_DIR` (if set) else `~/.dokk/credentials.json`, mode
//! `0600` (unix), written atomically via a private temp file + rename.
//! Contains either an `sk-...` API key (REST only) or native PKCE session
//! tokens (REST + realtime) — contract rule 2.

use std::fmt;
use std::fs;
use std::io::{self, Write as _};
use std::path::PathBuf;

use dokk_client::auth::SessionTokens;
use dokk_client::AuthSource;
use serde::{Deserialize, Serialize};

/// Default rocket-server URL (docs/agents/_playbook.md environment facts).
pub const DEFAULT_SERVER: &str = "https://rocket-server.falcon-lydian.ts.net:8443";

/// On-disk credential state.
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Credentials {
    /// Stored server URL (empty → use flag/env/default precedence).
    #[serde(default)]
    pub server_url: String,
    /// `sk-...` REST API key, when logged in by key.
    #[serde(default)]
    pub api_key: Option<String>,
    /// Native-client PKCE session, when logged in by browser.
    #[serde(default)]
    pub session: Option<SessionTokens>,
}

/// Manual `Debug` so credentials/key material never appear in logs.
impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials")
            .field("server_url", &self.server_url)
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .field("session", &self.session.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

impl Credentials {
    /// Directory holding `credentials.json`.
    #[must_use]
    pub fn config_dir() -> PathBuf {
        if let Ok(dir) = std::env::var("DOKK_CONFIG_DIR") {
            if !dir.is_empty() {
                return PathBuf::from(dir);
            }
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        PathBuf::from(home).join(".dokk")
    }

    /// Load credentials; missing or corrupt files degrade to empty state.
    pub fn load(dir: &std::path::Path) -> Self {
        let path = dir.join("credentials.json");
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    /// Persist atomically with `0600` permissions (unix); directory is created
    /// `0700`. The temp file is created with mode `0600` via `OpenOptionsExt`
    /// so there is never a world-readable window, then renamed into place.
    ///
    /// # Errors
    ///
    /// Propagates filesystem/serialization errors.
    pub fn save(&self, dir: &std::path::Path) -> io::Result<PathBuf> {
        fs::create_dir_all(dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        }
        let data = serde_json::to_vec_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let path = dir.join("credentials.json");
        let mut last_err = None;
        for attempt in 0_u32..100 {
            let tmp = dir.join(format!(
                ".credentials.json.tmp.{}.{}",
                std::process::id(),
                attempt
            ));
            match create_private_file(&tmp) {
                Ok(mut file) => {
                    let result = (|| -> io::Result<()> {
                        file.write_all(&data)?;
                        file.sync_all()?;
                        drop(file);
                        fs::rename(&tmp, &path)
                    })();
                    if let Err(err) = result {
                        let _ = fs::remove_file(&tmp);
                        return Err(err);
                    }
                    return Ok(path);
                }
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                    last_err = Some(err);
                }
                Err(err) => return Err(err),
            }
        }
        Err(last_err.unwrap_or_else(|| io::Error::other("could not create temp credential file")))
    }

    /// The stored credential, preferring the PKCE session (rule 2 superset).
    #[must_use]
    pub fn auth_source(&self) -> AuthSource {
        if let Some(tokens) = &self.session {
            return AuthSource::Session(tokens.clone());
        }
        if let Some(key) = &self.api_key {
            return AuthSource::ApiKey(key.clone());
        }
        AuthSource::Anonymous
    }

    /// Secret-free one-line summary for `dokk status`.
    #[must_use]
    pub fn masked_mode(&self) -> String {
        match (&self.session, &self.api_key) {
            (Some(_), _) => "session (PKCE)".to_string(),
            (None, Some(_)) => format!(
                "api-key ({})",
                mask_key(self.api_key.as_deref().unwrap_or_default())
            ),
            (None, None) => "none".to_string(),
        }
    }
}

fn create_private_file(path: &std::path::Path) -> io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// Mask any key material for display: never echo more than the scheme.
#[must_use]
pub fn mask_key(key: &str) -> String {
    if key.is_empty() {
        "none".to_string()
    } else if key.starts_with("sk-") {
        "sk-***".to_string()
    } else {
        "***".to_string()
    }
}

/// Secret-free description of an [`AuthSource`] for `dokk status`.
#[must_use]
pub fn masked_auth(auth: &AuthSource) -> String {
    match auth {
        AuthSource::Session(_) => "session (PKCE)".to_string(),
        AuthSource::ApiKey(key) => format!("api-key ({})", mask_key(key)),
        AuthSource::Anonymous => "none".to_string(),
    }
}

/// Server precedence: `--server` flag > `$DOKK_SERVER` > stored credentials >
/// built-in default.
#[must_use]
pub fn resolve_server(flag: Option<&str>, env: Option<&str>, creds: &Credentials) -> String {
    flag.map(str::to_string)
        .or_else(|| env.map(str::to_string))
        .or_else(|| (!creds.server_url.is_empty()).then(|| creds.server_url.clone()))
        .unwrap_or_else(|| DEFAULT_SERVER.to_string())
}

/// Credential precedence: explicit flag > `$DOKK_API_KEY` > stored credentials
/// (PKCE session first, then stored API key) > none.
///
/// `DOKK_API_KEY` is REST-only (`sk-...`), matching `.env.example`; when set it
/// overrides stored credentials. Empty values are treated as unset.
#[must_use]
pub fn resolve_auth(flag: Option<&str>, env: Option<&str>, creds: &Credentials) -> AuthSource {
    if let Some(key) = flag.filter(|k| !k.is_empty()) {
        return AuthSource::ApiKey(key.to_string());
    }
    if let Some(key) = env.filter(|k| !k.is_empty()) {
        return AuthSource::ApiKey(key.to_string());
    }
    creds.auth_source()
}

/// Format Unix milliseconds as `YYYY-MM-DD HH:MM` UTC (civil-from-days).
#[must_use]
pub fn format_unix_ms(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}",
        sod / 3600,
        (sod % 3600) / 60
    )
}

/// Format Unix **seconds** as `YYYY-MM-DD HH:MM` UTC.
#[must_use]
pub fn format_unix_s(seconds: i64) -> String {
    format_unix_ms(seconds.saturating_mul(1000))
}

/// Howard Hinnant's `civil_from_days` (days since Unix epoch → Y-M-D UTC).
///
/// The `as u32` casts below are exact: `d` lands in [1, 31] and `m` in [1, 12]
/// for every input by construction of the algorithm.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_key_never_leaks_material() {
        assert_eq!(mask_key("sk-abcdef1234567890"), "sk-***");
        assert_eq!(mask_key("weird"), "***");
        assert_eq!(mask_key(""), "none");
    }

    #[test]
    fn server_precedence_flag_env_store_default() {
        let stored = Credentials {
            server_url: "https://stored.test".into(),
            api_key: None,
            session: None,
        };
        assert_eq!(
            resolve_server(Some("https://flag"), Some("https://env"), &stored),
            "https://flag"
        );
        assert_eq!(
            resolve_server(None, Some("https://env"), &stored),
            "https://env"
        );
        assert_eq!(resolve_server(None, None, &stored), "https://stored.test");
        assert_eq!(
            resolve_server(None, None, &Credentials::default()),
            DEFAULT_SERVER
        );
    }

    #[test]
    fn auth_precedence_flag_env_store_default() {
        let stored = Credentials {
            server_url: String::new(),
            api_key: Some("sk-stored".into()),
            session: Some(SessionTokens {
                session_id: "sess".into(),
                access_token: "at".into(),
                refresh_token: Some("rt".into()),
                expires_at_unix_ms: 1,
                refresh_expires_at_unix_ms: 2,
            }),
        };
        assert!(matches!(
            resolve_auth(Some("sk-flag"), Some("sk-env"), &stored),
            AuthSource::ApiKey(ref k) if k == "sk-flag"
        ));
        assert!(matches!(
            resolve_auth(None, Some("sk-env"), &stored),
            AuthSource::ApiKey(ref k) if k == "sk-env"
        ));
        // empty env falls back to stored
        assert!(matches!(
            resolve_auth(None, Some(""), &stored),
            AuthSource::Session(_)
        ));
        assert!(matches!(
            resolve_auth(None, None, &stored),
            AuthSource::Session(_)
        ));
        let key_only = Credentials {
            api_key: Some("sk-stored".into()),
            ..Credentials::default()
        };
        assert!(matches!(
            resolve_auth(None, None, &key_only),
            AuthSource::ApiKey(ref k) if k == "sk-stored"
        ));
        assert!(matches!(
            resolve_auth(None, None, &Credentials::default()),
            AuthSource::Anonymous
        ));
    }

    #[test]
    fn credentials_debug_is_redacted() {
        let creds = Credentials {
            server_url: "https://x.test".into(),
            api_key: Some("sk-very-secret".into()),
            session: Some(SessionTokens {
                session_id: "sess-id".into(),
                access_token: "access-secret".into(),
                refresh_token: Some("refresh-secret".into()),
                expires_at_unix_ms: 1,
                refresh_expires_at_unix_ms: 2,
            }),
        };
        let dbg = format!("{creds:?}");
        for secret in [
            "sk-very-secret",
            "access-secret",
            "refresh-secret",
            "sess-id",
        ] {
            assert!(!dbg.contains(secret), "leaked {secret} in {dbg}");
        }
        assert!(dbg.contains("https://x.test"));
        assert!(dbg.contains("<redacted>"));
    }

    #[test]
    fn format_unix_ms_known_dates() {
        assert_eq!(format_unix_ms(0), "1970-01-01 00:00");
        // 2024-01-01 00:00:00 UTC
        assert_eq!(format_unix_ms(1_704_067_200_000), "2024-01-01 00:00");
        // 2024-02-29 (leap) 13:45
        assert_eq!(format_unix_ms(1_709_214_300_000), "2024-02-29 13:45");
        // pre-epoch inputs clamp sanely via div_euclid
        assert_eq!(format_unix_ms(-1), "1969-12-31 23:59");
        assert_eq!(format_unix_s(1_704_067_200), "2024-01-01 00:00");
    }

    #[test]
    fn credentials_roundtrip_and_session_precedence() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().to_path_buf();
        let creds = Credentials {
            server_url: "https://x.test".into(),
            api_key: Some("sk-zzz".into()),
            session: Some(SessionTokens {
                session_id: "sess-1".into(),
                access_token: "a".into(),
                refresh_token: Some("r".into()),
                expires_at_unix_ms: 1,
                refresh_expires_at_unix_ms: 2,
            }),
        };
        let path = creds.save(&dir).unwrap();
        assert!(path.exists());
        let loaded = Credentials::load(&dir);
        assert_eq!(loaded, creds);
        // session wins over api key (rule 2 superset)
        assert!(matches!(loaded.auth_source(), AuthSource::Session(_)));
        assert!(loaded.masked_mode().contains("session"));
    }

    #[cfg(unix)]
    #[test]
    fn credentials_file_mode_is_0600_without_leftover_temp() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().to_path_buf();
        let path = Credentials::default().save(&dir).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let dir_mode = fs::metadata(&dir).unwrap().permissions().mode();
        assert_eq!(dir_mode & 0o777, 0o700);
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .filter(|name| name.to_string_lossy().contains(".tmp."))
            .collect();
        assert!(
            leftovers.is_empty(),
            "temp files left behind: {leftovers:?}"
        );
    }

    #[test]
    fn corrupt_file_degrades_to_default() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().to_path_buf();
        fs::write(dir.join("credentials.json"), b"not json").unwrap();
        assert_eq!(Credentials::load(&dir), Credentials::default());
    }
}
