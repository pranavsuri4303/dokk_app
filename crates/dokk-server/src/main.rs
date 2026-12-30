//! dokk-server binary — composition root only.
//!
//! Reads config from environment, initialises tracing, creates the sqlx
//! pool, runs migrations, and starts the axum HTTP server with graceful
//! shutdown on SIGTERM / SIGINT.

use std::net::SocketAddr;
use std::sync::Arc;

use dokk_server::app::{build_router, AppState, StoreSet};
use dokk_server::completions::providers::{OllamaProvider, OpenAiProvider, Provider};
use dokk_server::config;
use dokk_server::infra::{
    PgAccessGrantStore, PgApiKeyStore, PgApprovalStore, PgAuxModelStore, PgChatStore,
    PgCompactionStore, PgConfigStore, PgConnectionStore, PgCredentialStore, PgEventLogStore,
    PgFileStore, PgFolderStore, PgGroupStore, PgKnowledgeChunkStore, PgKnowledgeStore,
    PgMcpServerStore, PgMessageStore, PgModelStore, PgPinStore, PgPromptStore,
    PgSessionSearchStore, PgSessionStore, PgToolServerStore, PgUserStore, PgWorkspaceStore,
};
use dokk_server::realtime::{build_socket_io, RealtimeContext};
use dokk_server::store::ConfigStore;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tokio::signal;
use tracing::info;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    config::init_tracing();

    let cfg = config::from_env()?;
    info!(
        database_url = %cfg.database_url.chars().take(8).chain("...".chars()).collect::<String>(),
        bind = %cfg.bind,
        "dokk-server starting"
    );

    let pool = PgPoolOptions::new()
        .min_connections(2)
        .max_connections(10)
        .connect(&cfg.database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    let http_client = reqwest::Client::builder()
        .build()
        .expect("reqwest client construction is infallible with defaults");

    let openai_provider: Option<Arc<dyn Provider>> = cfg.openai_base_url.as_ref().map(|url| {
        Arc::new(OpenAiProvider::new(
            http_client.clone(),
            url.clone(),
            cfg.openai_api_key.clone().unwrap_or_default(),
        )) as Arc<dyn Provider>
    });

    let ollama: Arc<dyn Provider> = Arc::new(OllamaProvider::new(
        http_client.clone(),
        cfg.ollama_base_url.clone(),
    ));

    let users = Arc::new(PgUserStore::new(pool.clone()));
    let credentials = Arc::new(PgCredentialStore::new(pool.clone()));
    let sessions = Arc::new(PgSessionStore::new(pool.clone()));
    let chats = Arc::new(PgChatStore::new(pool.clone()));
    let configs = Arc::new(PgConfigStore::new(pool.clone()));

    // Realtime mount built from the stores it needs; its broadcast handle
    // becomes the StoreSet field so handlers can emit socket events.
    let mount = build_socket_io(RealtimeContext {
        users: users.clone(),
        credentials: credentials.clone(),
        sessions: sessions.clone(),
        chats: chats.clone(),
        jwt_secret: cfg.jwt_secret.clone(),
    });

    // Persisted signup gate wins over the env default (configs lane).
    let signup_enabled = match configs.get_signup_enabled().await? {
        Some(persisted) => persisted,
        None => cfg.enable_signup,
    };

    let state = AppState {
        stores: Arc::new(StoreSet {
            users,
            credentials,
            sessions,
            api_keys: Arc::new(PgApiKeyStore::new(pool.clone())),
            chats,
            folders: Arc::new(PgFolderStore::new(pool.clone())),
            messages: Arc::new(PgMessageStore::new(pool.clone())),
            models: Arc::new(PgModelStore::new(pool.clone())),
            pins: Arc::new(PgPinStore::new(pool.clone())),
            prompts: Arc::new(PgPromptStore::new(pool.clone())),
            tools: Arc::new(PgToolServerStore::new(pool.clone())),
            files: Arc::new(PgFileStore::new(pool.clone())),
            connections: Arc::new(PgConnectionStore::new(pool.clone())),
            configs,
            groups: Arc::new(PgGroupStore::new(pool.clone())),
            access_grants: Arc::new(PgAccessGrantStore::new(pool.clone())),
            knowledge: Arc::new(PgKnowledgeStore::new(pool.clone())),
            knowledge_chunks: Arc::new(PgKnowledgeChunkStore::new(pool.clone())),
            realtime: mount.handle,
            session_events: Arc::new(PgEventLogStore::new(pool.clone())),
            approvals: Arc::new(PgApprovalStore::new(pool.clone())),
            mcp: Arc::new(PgMcpServerStore::new(pool.clone())),
            workspaces: Arc::new(PgWorkspaceStore::new(pool.clone())),
            search: Arc::new(PgSessionSearchStore::new(pool.clone())),
            compactions: Arc::new(PgCompactionStore::new(pool.clone())),
            aux_models: Arc::new(PgAuxModelStore::new(pool.clone())),
        }),
        jwt_secret: cfg.jwt_secret.clone(),
        default_user_role: cfg.default_user_role.clone(),
        signup_enabled: Arc::new(std::sync::atomic::AtomicBool::new(signup_enabled)),
        openai_provider,
        ollama_provider: Some(ollama),
    };

    // Socket.IO layer intercepts /ws/socket.io (contract realtime.json).
    let router = build_router(state).layer(mount.layer);
    let addr: SocketAddr = cfg.bind.parse()?;
    info!(%addr, "listening");

    let listener = TcpListener::bind(addr).await?;
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }

    info!("shutdown signal received, draining...");
}
