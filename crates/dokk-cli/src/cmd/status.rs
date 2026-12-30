//! `dokk status` — resolved server, masked auth mode, reachability probe.
//! Offline-tolerant: an invalid URL or unreachable server still prints a
//! report instead of failing, and no secret material is ever echoed.

use std::sync::Arc;

use anyhow::Context as _;
use dokk_client::transport::HttpTransport;
use dokk_client::{DokkClient, DokkClientError};

use crate::client;
use crate::config::{self, Credentials};

/// Show resolved server, masked auth mode, and server reachability.
///
/// # Errors
///
/// Client construction failure after the transport built successfully.
pub async fn run(
    server: &str,
    dir: &std::path::Path,
    creds: &Credentials,
    env_api_key: Option<&str>,
) -> anyhow::Result<()> {
    let mut creds = creds.clone();
    println!("server:  {server}");
    let Ok(transport) = HttpTransport::new(server) else {
        println!("auth:    none");
        println!("health:  invalid server URL — cannot probe");
        return Ok(());
    };
    let transport = Arc::new(transport);
    let auth = config::resolve_auth(None, env_api_key, &creds);
    // Refresh the PKCE session before probing identity (A21). A failed
    // refresh warns but still probes with the stored credential, so an
    // offline/expired session cannot hide server reachability.
    let auth = match client::refreshed_auth(transport.as_ref(), &auth, &mut creds, dir).await {
        Ok(auth) => auth,
        Err(e) => {
            eprintln!("dokk: warning: session refresh failed: {e}");
            auth
        }
    };
    let auth_display = if env_api_key.is_some() {
        config::masked_auth(&auth)
    } else {
        creds.masked_mode()
    };
    println!("auth:    {auth_display}");
    let client = DokkClient::new(server, transport, auth).context("invalid server URL")?;
    // Prefer the authenticated identity probe; fall back to /health so an
    // unauthenticated `status` still answers the reachability question.
    match client.whoami().await {
        Ok(me) => {
            let name = me
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("?");
            println!("health:  REACHABLE — authenticated as {name}");
        }
        Err(DokkClientError::Http { status, .. }) if status == 401 || status == 403 => {
            println!("health:  REACHABLE — but credential rejected (HTTP {status})");
        }
        Err(e) => match client.health().await {
            Ok(_) => println!("health:  REACHABLE (unauthenticated) — identity probe failed: {e}"),
            Err(e2) => println!("health:  UNREACHABLE — {e2}"),
        },
    }
    Ok(())
}
