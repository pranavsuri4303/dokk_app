//! `dokk login` — native-client PKCE browser flow (rule 2), or a REST-only
//! `sk-...` key read from stdin (`--api-key-stdin`, A10 — never argv).

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use dokk_client::auth::PkceFlow;
use dokk_client::transport::HttpTransport;

use crate::client;
use crate::config::{self, Credentials};

/// PKCE callback wait budget.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);

/// Authenticate against `server`, persisting the credential into `dir`.
///
/// # Errors
///
/// Stdin read, credential write, or PKCE flow failure.
pub async fn run(dir: &std::path::Path, server: &str, api_key_stdin: bool) -> anyhow::Result<()> {
    let mut creds = Credentials::load(dir);
    creds.server_url = server.to_string();
    if api_key_stdin {
        let key = client::read_api_key_from_stdin()?;
        if !key.starts_with("sk-") {
            eprintln!(
                "dokk: warning: keys issued by Open WebUI start with `sk-`; \
                 this credential will be sent as-is"
            );
        }
        creds.session = None;
        creds.api_key = Some(key);
        let path = creds.save(dir)?;
        println!(
            "stored api-key credential ({})",
            config::mask_key(creds.api_key.as_deref().unwrap_or_default())
        );
        println!("wrote {}", path.display());
        return Ok(());
    }

    // Native-client PKCE flow (rule 2): loopback callback, browser approval.
    let transport = Arc::new(
        HttpTransport::new(server).with_context(|| format!("invalid server URL `{server}`"))?,
    );
    let flow = PkceFlow::new(server, transport, LOGIN_TIMEOUT);
    println!("starting PKCE session login against {server} …");
    let pending = flow
        .start_with(|url| {
            println!("\nOpen this URL in your browser to approve the login request:\n\n  {url}\n");
            println!(
                "waiting up to {}s for the loopback callback …",
                LOGIN_TIMEOUT.as_secs()
            );
        })
        .await
        .context("PKCE login flow failed")?;
    creds.api_key = None;
    creds.session = Some(pending.tokens);
    let path = creds.save(dir)?;
    println!(
        "session established (expires {}); wrote {}",
        config::format_unix_ms(creds.session.as_ref().map_or(0, |t| t.expires_at_unix_ms)),
        path.display()
    );
    Ok(())
}
