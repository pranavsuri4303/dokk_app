//! `dokk chats` — list chats (`page`/`limit`, vendor caps limit at 60) or
//! show one flattened thread. Rule 1: the DAG is flattened `currentId → root`
//! inside `dokk-client` before it reaches this layer; list `updated_at` is Unix
//! seconds (formatted explicitly, never guessed by magnitude).

use anyhow::Context as _;

use crate::client;
use crate::config::{self, Credentials};

/// List chats, or show one flattened thread when `show_id` is set.
///
/// # Errors
///
/// Auth, list, or fetch failure.
pub async fn run(
    server: &str,
    dir: &std::path::Path,
    creds: &Credentials,
    env_api_key: Option<&str>,
    page: Option<u32>,
    limit: Option<u32>,
    show_id: Option<String>,
) -> anyhow::Result<()> {
    let mut creds = creds.clone();
    let client = client::client_for(server, dir, &mut creds, env_api_key).await?;
    match show_id {
        None => {
            let list = if page.is_none() && limit.is_none() {
                client.list_chats().await.context("listing chats")?
            } else {
                client
                    .list_chats_page(page, limit)
                    .await
                    .context("listing chats")?
            };
            let id_w = list
                .iter()
                .map(|c| c.id.chars().count())
                .max()
                .unwrap_or(2)
                .max(2);
            println!("{:<id_w$}  {:<32}  UPDATED", "ID", "TITLE");
            for c in list {
                let title: String = c.title.chars().take(32).collect();
                println!(
                    "{:<id_w$}  {:<32}  {}",
                    c.id,
                    title,
                    // Vendor list updated_at is Unix seconds.
                    config::format_unix_s(c.updated_at)
                );
            }
        }
        Some(id) => {
            let thread = client.chat_thread(&id).await.context("fetching chat")?;
            if thread.is_empty() {
                println!("(empty thread)");
            }
            for m in thread {
                println!("{}: {}", m.role, m.content);
            }
        }
    }
    Ok(())
}
