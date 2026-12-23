//! dokk — first-class CLI for the Dokk / `Open WebUI` core.
//!
//! Talks to `dokk-owui` directly (no `UniFFI`, per SPEC.md). All commands are
//! offline-tolerant where the contract allows (`dokk status`,
//! `dokk repo-context`) and never echo secret material.
//!
//! This file is the integrator-owned clap surface (invariant R2): the `Cli` /
//! `Command` definitions, their redacted `Debug`, and the dispatch match.
//! Command bodies live in `cmd/` (one file per domain, R1); shared
//! client/auth construction in `client.rs`. See `cmd/mod.rs` for the
//! extension pattern new domain lanes follow.

#![forbid(unsafe_code)]

mod client;
mod cmd;
mod config;

use std::fmt;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use config::Credentials;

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
    /// macOS repo context via `dokk-local` (Phase 3 / M4 stub)
    RepoContext,
    /// Live verification suite vs rocket-server (Lane 1.6 stub)
    Verify,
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
            Self::Verify => f.write_str("Verify"),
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
        Command::Login { api_key_stdin } => cmd::login::run(&dir, &server, api_key_stdin).await,
        Command::Status => cmd::status::run(&server, &dir, &creds, env_api_key.as_deref()).await,
        Command::Models => cmd::models::run(&server, &dir, &creds, env_api_key.as_deref()).await,
        Command::Chats {
            page,
            limit,
            action,
        } => {
            let show_id = action.map(|ChatsAction::Show { id }| id);
            cmd::chats::run(
                &server,
                &dir,
                &creds,
                env_api_key.as_deref(),
                page,
                limit,
                show_id,
            )
            .await
        }
        Command::Ask {
            prompt,
            model,
            chat_id,
        } => {
            cmd::ask::run(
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
        Command::RepoContext => cmd::repo_context::run(),
        Command::Verify => cmd::verify::run(&server, &dir, &creds, env_api_key.as_deref()).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::{error::ErrorKind, CommandFactory};
    use dokk_owui::transport::HttpTransport;
    use dokk_owui::Transport;
    use std::sync::Arc;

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
