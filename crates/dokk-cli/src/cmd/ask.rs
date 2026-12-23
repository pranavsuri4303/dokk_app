//! `dokk ask` — the server-side agentic loop (rule 3). The completion request
//! always carries `chat_id`, a per-request `id`, and `stream: true`; the wire
//! `session_id` is the socket.io connection id (`sid`), caller-supplied —
//! omitted while no socket is connected, never fabricated (audit §2.1).
//! Ctrl-C cancels the stream (A21).

use std::io::Write as _;

use anyhow::{bail, Context as _};
use dokk_owui::{AuthSource, ChatMessage, CompletionRequest, OwuiError, Role};
use futures::TryStreamExt as _;
use uuid::Uuid;

use crate::client;
use crate::config::Credentials;

/// Ask the server-side agentic loop; streams deltas to stdout.
///
/// # Errors
///
/// Missing PKCE session, model resolution, chat context fetch, or stream
/// failure.
pub async fn run(
    server: &str,
    dir: &std::path::Path,
    creds: &Credentials,
    env_api_key: Option<&str>,
    prompt: String,
    model: Option<String>,
    chat_id: Option<String>,
) -> anyhow::Result<()> {
    let mut creds = creds.clone();
    let client = client::client_for(server, dir, &mut creds, env_api_key).await?;
    // Rule 2 gate: completions require a PKCE session credential. The
    // credential only authorizes the request — the wire `session_id` is the
    // socket.io connection id (`sid`, vendor Chat.svelte:1817), which the CLI
    // cannot have until the Lane 1.1 realtime client lands.
    match client.auth() {
        AuthSource::Session(tokens) if !tokens.session_id.is_empty() => {}
        _ => bail!("PKCE session required — run dokk login"),
    }
    let model = match model {
        Some(m) => m,
        None => client
            .list_models()
            .await
            .context("no --model given and model list failed")?
            .first()
            .context("server lists no models")?
            .id
            .clone(),
    };
    let (chat_id, messages) = if let Some(id) = chat_id {
        // Align with core `send_message`: a missing chat (vendor 401/404) or
        // non-canonical fresh id starts a single-message thread.
        let thread = match client.chat_thread(&id).await {
            Ok(thread) => thread,
            Err(OwuiError::Http { status, .. }) if status == 401 || status == 404 => Vec::new(),
            Err(OwuiError::InvalidInput(_)) => Vec::new(),
            Err(err) => return Err(err).context("fetching chat context"),
        };
        let mut messages: Vec<ChatMessage> = thread
            .into_iter()
            .filter_map(|m| role_from_wire(&m.role).map(|role| ChatMessage::new(role, m.content)))
            .collect();
        messages.push(ChatMessage::new(Role::User, prompt));
        (id, messages)
    } else {
        let fresh = Uuid::new_v4().to_string();
        eprintln!("dokk: no --chat-id; starting new chat {fresh}");
        (fresh, vec![ChatMessage::new(Role::User, prompt)])
    };
    // Rule 3: chat_id + per-request id + stream=true, plus `session_id`
    // (socket.io `sid`) when available. No realtime client yet, so `None`:
    // the field is omitted on the wire exactly as vendor does while the
    // socket is disconnected — never the PKCE auth-session id, never a
    // placeholder. Lane 1.1 threads the real `sid` in here.
    let req = CompletionRequest::agentic(
        model.clone(),
        messages,
        chat_id.clone(),
        Uuid::new_v4().to_string(),
        None,
    );
    let mut stream = client.stream_completion(req);
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let mut got_any = false;
    let mut cancelled = false;
    loop {
        tokio::select! {
            biased;
            signal = tokio::signal::ctrl_c() => {
                let _ = signal;
                cancelled = true;
                eprintln!("\ndokk: cancelled");
                break;
            }
            item = stream.try_next() => {
                match item.context("streaming completion")? {
                    Some(chunk) => {
                        let text = chunk.delta_text();
                        if !text.is_empty() {
                            got_any = true;
                            write!(out, "{text}")?;
                            out.flush()?;
                        }
                    }
                    None => break,
                }
            }
        }
    }
    if got_any {
        writeln!(out)?;
    } else if !cancelled {
        writeln!(out, "(no text deltas — tool-only or empty response)")?;
    }
    eprintln!("dokk: chat_id={chat_id} model={model}");
    Ok(())
}

fn role_from_wire(role: &str) -> Option<Role> {
    match role {
        "user" => Some(Role::User),
        "assistant" => Some(Role::Assistant),
        "system" => Some(Role::System),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_from_wire_maps_known_roles_and_rejects_unknown() {
        assert!(matches!(role_from_wire("user"), Some(Role::User)));
        assert!(matches!(role_from_wire("assistant"), Some(Role::Assistant)));
        assert!(matches!(role_from_wire("system"), Some(Role::System)));
        // Unknown wire roles are dropped from the context, never guessed.
        assert!(role_from_wire("tool").is_none());
        assert!(role_from_wire("").is_none());
    }
}
