//! `dokk models` — list Workspace Models (`GET /api/v1/models`). Rule 5:
//! subagents are selected by model id from this list; no client-side registry.
//!
//! Minimal exemplar for new domain commands (see [`super`]).

use anyhow::{bail, Context as _};

use crate::client;
use crate::config::Credentials;

/// List models the server exposes for the resolved credential.
///
/// # Errors
///
/// No stored credential, or the list request fails.
pub async fn run(
    server: &str,
    dir: &std::path::Path,
    creds: &Credentials,
    env_api_key: Option<&str>,
) -> anyhow::Result<()> {
    let mut creds = creds.clone();
    let client = client::client_for(server, dir, &mut creds, env_api_key).await?;
    if !client.auth().is_authenticated() {
        bail!("no credential stored — run `dokk login --api-key-stdin` or `dokk login` first");
    }
    let list = client.list_models().await.context("listing models")?;
    let id_w = list
        .iter()
        .map(|m| m.id.chars().count())
        .max()
        .unwrap_or(2)
        .max(2);
    println!("{:<id_w$}  NAME", "ID");
    for m in list {
        println!("{:<id_w$}  {}", m.id, m.display());
    }
    Ok(())
}
