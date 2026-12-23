//! dokk — first-class CLI for the Dokk / `Open WebUI` core.
//!
//! Talks to `dokk-owui` directly (no `UniFFI`, per SPEC.md). All commands are
//! offline-tolerant where the contract allows (`dokk status`,
//! `dokk repo-context`) and never echo secret material.

#![forbid(unsafe_code)]

mod config;

use std::fmt;
use std::io::{Read as _, Write as _};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Context as _};
use clap::{Parser, Subcommand};
use config::Credentials;
use dokk_owui::auth::{ensure_fresh_session, PkceFlow};
use dokk_owui::transport::HttpTransport;
use dokk_owui::{AuthSource, ChatMessage, CompletionRequest, OwuiClient, OwuiError, Role};
use futures::TryStreamExt as _;
use uuid::Uuid;

/// PKCE callback wait budget.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Parser)]
#[command(
    name = "dokk",
    version,
    about = "Dokk — native client for rocket-server (Open WebUI v0.14.3)"
)]
struct Cli {
    /// Server URL; overrides `$DOKK_SERVER` and stored credentials
    #[arg(long, global = true)]
    server: Option<String>,

    #[command(subcommand)]
    command: Command,
}

/// Manual redacted `Debug`: never echo prompt text or credentials from argv.
impl fmt::Debug for Cli {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cli")
            .field("server", &self.server)
            .field("command", &self.command)
            .finish()
    }
}

#[derive(Subcommand)]
enum Command {
    /// Authenticate: bare runs the PKCE browser flow; `--api-key-stdin` stores REST creds
    Login {
        /// Read an `sk-...` API key from stdin (REST only — not realtime)
        #[arg(long)]
        api_key_stdin: bool,
    },
    /// Show resolved server, masked auth mode, and server reachability
    Status,
    /// List models (`GET /api/v1/models`)
    Models,
    /// List chats, or show one flattened thread (`dokk chats show <ID>`)
    Chats {
        /// 1-indexed page number (vendor caps limit at 60)
        #[arg(long)]
        page: Option<u32>,
        /// Page size (1-60)
        #[arg(long)]
        limit: Option<u32>,
        #[command(subcommand)]
        action: Option<ChatsAction>,
    },
    /// Ask the server-side agentic loop; streams deltas to stdout
    Ask {
        /// Prompt text
        prompt: String,
        /// Model id (default: first model the server lists)
        #[arg(long)]
        model: Option<String>,
        /// Existing chat id (default: a fresh uuid)
        #[arg(long)]
        chat_id: Option<String>,
    },
    /// macOS repo context via `dokk-local` (Milestone 3 stub)
    RepoContext,
}

/// Manual redacted `Debug` for commands.
impl fmt::Debug for Command {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Login { api_key_stdin } => f
                .debug_struct("Login")
                .field("api_key_stdin", api_key_stdin)
                .finish(),
            Self::Status => f.write_str("Status"),
            Self::Models => f.write_str("Models"),
            Self::Chats {
                page,
                limit,
                action,
            } => f
                .debug_struct("Chats")
                .field("page", page)
                .field("limit", limit)
                .field("action", action)
                .finish(),
            Self::Ask { .. } => f.write_str("Ask(<redacted>)"),
            Self::RepoContext => f.write_str("RepoContext"),
        }
    }
}

#[derive(Subcommand)]
enum ChatsAction {
    /// Print the flattened active branch (`currentId → root`, root first)
    Show {
        /// Chat uuid
        id: String,
    },
}

impl fmt::Debug for ChatsAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Show { id } => f.debug_struct("Show").field("id", id).finish(),
        }
    }
}

fn main() -> ExitCode {
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    match rt.block_on(realmain()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("dokk: error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

async fn realmain() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let dir = Credentials::config_dir();
    let creds = Credentials::load(&dir);
    let env_server = std::env::var("DOKK_SERVER").ok().filter(|s| !s.is_empty());
    let env_api_key = std::env::var("DOKK_API_KEY").ok().filter(|s| !s.is_empty());
    let server = config::resolve_server(cli.server.as_deref(), env_server.as_deref(), &creds);

    match cli.command {
        Command::Login { api_key_stdin } => login(&dir, &server, api_key_stdin).await,
        Command::Status => status(&server, &dir, &creds, env_api_key.as_deref()).await,
        Command::Models => models(&server, &dir, &creds, env_api_key.as_deref()).await,
        Command::Chats {
            page,
            limit,
            action,
        } => {
            chats(
                &server,
                &dir,
                &creds,
                env_api_key.as_deref(),
                page,
                limit,
                action,
            )
            .await
        }
        Command::Ask {
            prompt,
            model,
            chat_id,
        } => {
            ask(
                &server,
                &dir,
                &creds,
                env_api_key.as_deref(),
                prompt,
                model,
                chat_id,
            )
            .await
        }
        Command::RepoContext => {
            println!("repo-context lands in Milestone 3 (dokk-local)");
            Ok(())
        }
    }
}

/// Build a client with rule-2-appropriate auth; refreshes expiring sessions
/// and persists the rotated tokens.
async fn client_for(
    server: &str,
    dir: &std::path::Path,
    creds: &mut Credentials,
    env_api_key: Option<&str>,
) -> anyhow::Result<OwuiClient> {
    let transport = Arc::new(
        HttpTransport::new(server).with_context(|| format!("invalid server URL `{server}`"))?,
    );
    let mut auth = config::resolve_auth(None, env_api_key, creds);
    if let AuthSource::Session(tokens) = auth.clone() {
        let fresh = ensure_fresh_session(transport.as_ref(), &tokens)
            .await
            .map_err(|e| {
                anyhow::Error::from(e).context("session expired; run `dokk login` again")
            })?;
        if fresh != tokens {
            creds.session = Some(fresh.clone());
            if let Err(e) = creds.save(dir) {
                eprintln!("dokk: warning: could not persist refreshed session: {e}");
            }
        }
        auth = AuthSource::Session(fresh);
    }
    OwuiClient::new(server, transport, auth).context("building owui client")
}

fn read_api_key_from_stdin() -> anyhow::Result<String> {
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

async fn login(dir: &std::path::Path, server: &str, api_key_stdin: bool) -> anyhow::Result<()> {
    let mut creds = Credentials::load(dir);
    creds.server_url = server.to_string();
    if api_key_stdin {
        let key = read_api_key_from_stdin()?;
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

async fn status(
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
    let mut auth = config::resolve_auth(None, env_api_key, &creds);
    // Refresh the PKCE session before probing identity.
    if let AuthSource::Session(tokens) = auth.clone() {
        match ensure_fresh_session(transport.as_ref(), &tokens).await {
            Ok(fresh) => {
                if fresh != tokens {
                    creds.session = Some(fresh.clone());
                    if let Err(e) = creds.save(dir) {
                        eprintln!("dokk: warning: could not persist refreshed session: {e}");
                    }
                }
                auth = AuthSource::Session(fresh);
            }
            Err(e) => {
                eprintln!("dokk: warning: session refresh failed: {e}");
            }
        }
    }
    let auth_display = if env_api_key.is_some() {
        config::masked_auth(&auth)
    } else {
        creds.masked_mode()
    };
    println!("auth:    {auth_display}");
    let client = OwuiClient::new(server, transport, auth).context("invalid server URL")?;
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
        Err(OwuiError::Http { status, .. }) if status == 401 || status == 403 => {
            println!("health:  REACHABLE — but credential rejected (HTTP {status})");
        }
        Err(e) => match client.health().await {
            Ok(_) => println!("health:  REACHABLE (unauthenticated) — identity probe failed: {e}"),
            Err(e2) => println!("health:  UNREACHABLE — {e2}"),
        },
    }
    Ok(())
}

async fn models(
    server: &str,
    dir: &std::path::Path,
    creds: &Credentials,
    env_api_key: Option<&str>,
) -> anyhow::Result<()> {
    let mut creds = creds.clone();
    let client = client_for(server, dir, &mut creds, env_api_key).await?;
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

async fn chats(
    server: &str,
    dir: &std::path::Path,
    creds: &Credentials,
    env_api_key: Option<&str>,
    page: Option<u32>,
    limit: Option<u32>,
    action: Option<ChatsAction>,
) -> anyhow::Result<()> {
    let mut creds = creds.clone();
    let client = client_for(server, dir, &mut creds, env_api_key).await?;
    match action {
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
        Some(ChatsAction::Show { id }) => {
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

fn role_from_wire(role: &str) -> Option<Role> {
    match role {
        "user" => Some(Role::User),
        "assistant" => Some(Role::Assistant),
        "system" => Some(Role::System),
        _ => None,
    }
}

async fn ask(
    server: &str,
    dir: &std::path::Path,
    creds: &Credentials,
    env_api_key: Option<&str>,
    prompt: String,
    model: Option<String>,
    chat_id: Option<String>,
) -> anyhow::Result<()> {
    let mut creds = creds.clone();
    let client = client_for(server, dir, &mut creds, env_api_key).await?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use clap::{error::ErrorKind, CommandFactory};
    use dokk_owui::Transport;

    #[test]
    fn parses_all_subcommands() {
        assert!(matches!(
            Cli::try_parse_from(["dokk", "login", "--api-key-stdin"])
                .unwrap()
                .command,
            Command::Login {
                api_key_stdin: true
            }
        ));
        // API keys must never travel in argv.
        assert!(Cli::try_parse_from(["dokk", "login", "--api-key", "sk-x"]).is_err());
        assert!(matches!(
            Cli::try_parse_from(["dokk", "status"]).unwrap().command,
            Command::Status
        ));
        assert!(matches!(
            Cli::try_parse_from(["dokk", "models"]).unwrap().command,
            Command::Models
        ));
        let cli = Cli::try_parse_from(["dokk", "--server", "https://alt", "chats", "show", "id-1"])
            .unwrap();
        assert_eq!(cli.server.as_deref(), Some("https://alt"));
        assert!(matches!(
            cli.command,
            Command::Chats { action: Some(ChatsAction::Show { ref id }), .. } if id == "id-1"
        ));
        let cli = Cli::try_parse_from(["dokk", "chats", "--page", "2", "--limit", "60"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Chats {
                page: Some(2),
                limit: Some(60),
                action: None
            }
        ));
        let cli = Cli::try_parse_from([
            "dokk",
            "ask",
            "hello world",
            "--model",
            "qwen4-max",
            "--chat-id",
            "c1",
        ])
        .unwrap();
        assert!(matches!(cli.command, Command::Ask { .. }));
        assert!(matches!(
            Cli::try_parse_from(["dokk", "repo-context"])
                .unwrap()
                .command,
            Command::RepoContext
        ));
    }

    #[test]
    fn help_lists_every_command_and_only_stdin_api_key() {
        let cmd = <Cli as clap::CommandFactory>::command();
        let err = cmd
            .try_get_matches_from(["dokk", "definitely-not-a-command"])
            .unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidSubcommand);
        let help = Cli::command().render_help().to_string();
        for name in ["login", "status", "models", "chats", "ask", "repo-context"] {
            assert!(help.contains(name), "help must list `{name}`");
        }
        let mut cmd = <Cli as CommandFactory>::command();
        let login_help = cmd
            .find_subcommand_mut("login")
            .unwrap()
            .render_help()
            .to_string();
        assert!(
            login_help.contains("--api-key-stdin"),
            "login help must document --api-key-stdin"
        );
        assert!(
            !login_help.contains("--api-key ") && !login_help.contains("--api-key\n"),
            "login help must not accept an api key in argv: {login_help}"
        );
    }

    #[test]
    fn debug_output_redacts_ask_prompt() {
        let cli = Cli::try_parse_from(["dokk", "ask", "my secret prompt"]).unwrap();
        let dbg = format!("{cli:?}");
        assert!(!dbg.contains("my secret prompt"), "{dbg}");
    }

    #[test]
    fn ask_requires_prompt() {
        assert!(Cli::try_parse_from(["dokk", "ask"]).is_err());
    }

    #[test]
    fn default_server_constant_matches_contract() {
        assert_eq!(
            config::DEFAULT_SERVER,
            "https://rocket-server.falcon-lydian.ts.net:8443"
        );
    }

    #[test]
    fn transport_trait_object_builds_offline() {
        // Witness that HttpTransport satisfies the owui seam the CLI uses.
        let t: Arc<dyn Transport> = Arc::new(HttpTransport::new("https://x.test").unwrap());
        let _ = t;
    }
}
