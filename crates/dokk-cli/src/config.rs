//! Credential persistence for the `dokk` CLI.
//!
//! File: `$DOKK_CONFIG_DIR` (if set) else `~/.dokk/credentials.json`, mode
//! `0600` (unix). Contains either an `sk-...` API key (REST only) or native
//! PKCE session tokens (REST + realtime) — contract rule 2.

use std::fs;
use std::io;
use std::path::PathBuf;

use dokk_owui::auth::SessionTokens;
use dokk_owui::AuthSource;
use serde::{Deserialize, Serialize};

/// Default rocket-server URL (CLAUDE.md environment facts).
pub const DEFAULT_SERVER: &str = "https://rocket-server.falcon-lydian.ts.net:8443";

/// On-disk credential state.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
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

    /// Persist with `0600` permissions (unix); directory is created `0700`.
    pub fn save(&self, dir: &std::path::Path) -> io::Result<std::path::PathBuf> {
        fs::create_dir_all(dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        }
        let path = dir.join("credentials.json");
        fs::write(
            &path,
            serde_json::to_vec_pretty(self).expect("serializable"),
        )?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        }
        Ok(path)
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

/// Server precedence: `--server` flag > `$DOKK_SERVER` > stored credentials >
/// built-in default.
#[must_use]
pub fn resolve_server(flag: Option<&str>, env: Option<&str>, creds: &Credentials) -> String {
    flag.map(str::to_string)
        .or_else(|| env.map(str::to_string))
        .or_else(|| (!creds.server_url.is_empty()).then(|| creds.server_url.clone()))
        .unwrap_or_else(|| DEFAULT_SERVER.to_string())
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
    fn format_unix_ms_known_dates() {
        assert_eq!(format_unix_ms(0), "1970-01-01 00:00");
        // 2024-01-01 00:00:00 UTC
        assert_eq!(format_unix_ms(1_704_067_200_000), "2024-01-01 00:00");
        // 2024-02-29 (leap) 13:45
        assert_eq!(format_unix_ms(1_709_214_300_000), "2024-02-29 13:45");
        // pre-epoch inputs clamp sanely via div_euclid
        assert_eq!(format_unix_ms(-1), "1969-12-31 23:59");
    }

    #[test]
    fn credentials_roundtrip_and_session_precedence() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().to_path_buf();
        let creds = Credentials {
            server_url: "https://x.test".into(),
            api_key: Some("sk-zzz".into()),
            session: Some(SessionTokens {
                access_token: "a".into(),
                refresh_token: Some("r".into()),
                expires_at_unix_ms: 1,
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
    fn credentials_file_mode_is_0600() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().to_path_buf();
        let path = Credentials::default().save(&dir).unwrap();
        let mode = fs::metadata(path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn corrupt_file_degrades_to_default() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().to_path_buf();
        fs::write(dir.join("credentials.json"), b"not json").unwrap();
        assert_eq!(Credentials::load(&dir), Credentials::default());
    }
}
