//! Shared client/auth seam for every `dokk` command.
//!
//! Domain commands build their [`DokkClient`] through [`client_for`] and
//! refresh sessions through [`refreshed_auth`] instead of re-implementing
//! credential resolution (contract rule 2: `sk-...` keys are REST-only, PKCE
//! sessions auto-refresh). One shared seam keeps new commands out of the
//! frozen `main.rs` (invariant R2).

use std::io::Read as _;
use std::path::Path;
use std::sync::Arc;

use anyhow::{bail, Context as _};
use dokk_client::auth::ensure_fresh_session;
use dokk_client::transport::{HttpTransport, Transport};
use dokk_client::{AuthSource, DokkClient, DokkClientError};

use crate::config::{self, Credentials};

/// Build a client with rule-2-appropriate auth; refreshes expiring sessions
/// and persists the rotated tokens.
///
/// # Errors
///
/// Invalid server URL, a session that cannot refresh (the caller is told to
/// run `dokk login` again), or client construction failure.
pub async fn client_for(
    server: &str,
    dir: &Path,
    creds: &mut Credentials,
    env_api_key: Option<&str>,
) -> anyhow::Result<DokkClient> {
    let transport = Arc::new(
        HttpTransport::new(server).with_context(|| format!("invalid server URL `{server}`"))?,
    );
    let auth = config::resolve_auth(None, env_api_key, creds);
    let auth = refreshed_auth(transport.as_ref(), &auth, creds, dir)
        .await
        .map_err(|e| anyhow::Error::from(e).context("session expired; run `dokk login` again"))?;
    DokkClient::new(server, transport, auth).context("building dokk client")
}

/// Return `auth` with a fresh PKCE session when one is present, persisting
/// rotated tokens into `creds` (0600 atomic write via [`Credentials::save`]).
///
/// Non-session credentials pass through untouched and no request is issued.
/// A failed refresh is an error here; `status` chooses to warn and continue,
/// every other command aborts.
///
/// # Errors
///
/// Whatever [`ensure_fresh_session`] reports (expired without a refresh
/// token, network or auth failure).
pub async fn refreshed_auth(
    transport: &dyn Transport,
    auth: &AuthSource,
    creds: &mut Credentials,
    dir: &Path,
) -> Result<AuthSource, DokkClientError> {
    let AuthSource::Session(tokens) = auth else {
        return Ok(auth.clone());
    };
    let fresh = ensure_fresh_session(transport, tokens).await?;
    if fresh != *tokens {
        creds.session = Some(fresh.clone());
        if let Err(e) = creds.save(dir) {
            eprintln!("dokk: warning: could not persist refreshed session: {e}");
        }
    }
    Ok(AuthSource::Session(fresh))
}

/// Read an `sk-...` API key from stdin — keys never travel in argv (A10).
///
/// # Errors
///
/// Stdin read failure or empty input.
pub fn read_api_key_from_stdin() -> anyhow::Result<String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .context("reading API key from stdin")?;
    let key = input.trim().to_string();
    if key.is_empty() {
        bail!("--api-key-stdin received empty input");
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dokk_client::auth::SessionTokens;
    use dokk_client::MockTransport;

    fn fake_session() -> SessionTokens {
        SessionTokens {
            session_id: "sess".into(),
            access_token: "at".into(),
            refresh_token: Some("rt".into()),
            expires_at_unix_ms: 1,
            refresh_expires_at_unix_ms: 2,
        }
    }

    #[tokio::test]
    async fn client_for_builds_offline_with_anonymous_creds() {
        let dir = tempfile::tempdir().unwrap();
        let mut creds = Credentials::default();
        let client = client_for("https://x.test", dir.path(), &mut creds, None)
            .await
            .unwrap();
        assert!(matches!(client.auth(), AuthSource::Anonymous));
    }

    #[tokio::test]
    async fn client_for_rejects_invalid_server_url() {
        let dir = tempfile::tempdir().unwrap();
        let mut creds = Credentials::default();
        let err = client_for("not a url", dir.path(), &mut creds, None)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("invalid server URL"), "{err:#}");
    }

    #[tokio::test]
    async fn client_for_env_key_overrides_stored_session() {
        let dir = tempfile::tempdir().unwrap();
        let mut creds = Credentials {
            session: Some(fake_session()),
            ..Credentials::default()
        };
        let client = client_for("https://x.test", dir.path(), &mut creds, Some("sk-env"))
            .await
            .unwrap();
        assert!(matches!(client.auth(), AuthSource::ApiKey(ref k) if k == "sk-env"));
    }

    #[tokio::test]
    async fn refreshed_auth_passes_non_session_auth_through_without_io() {
        let dir = tempfile::tempdir().unwrap();
        let mut creds = Credentials::default();
        let transport = MockTransport::new();
        let auth = AuthSource::ApiKey("sk-test".into());
        let out = refreshed_auth(&transport, &auth, &mut creds, dir.path())
            .await
            .unwrap();
        assert!(matches!(out, AuthSource::ApiKey(ref k) if k == "sk-test"));
        assert_eq!(transport.call_count(), 0);
        assert!(!dir.path().join("credentials.json").exists());
    }
}
