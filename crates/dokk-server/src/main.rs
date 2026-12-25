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
    PgApiKeyStore, PgChatStore, PgCredentialStore, PgFolderStore, PgMessageStore, PgModelStore,
    PgPinStore, PgPromptStore, PgSessionStore, PgToolServerStore, PgUserStore,
};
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

    let state = AppState {
        stores: Arc::new(StoreSet {
            users: Arc::new(PgUserStore::new(pool.clone())),
            credentials: Arc::new(PgCredentialStore::new(pool.clone())),
            sessions: Arc::new(PgSessionStore::new(pool.clone())),
            api_keys: Arc::new(PgApiKeyStore::new(pool.clone())),
            chats: Arc::new(PgChatStore::new(pool.clone())),
            folders: Arc::new(PgFolderStore::new(pool.clone())),
            messages: Arc::new(PgMessageStore::new(pool.clone())),
            models: Arc::new(PgModelStore::new(pool.clone())),
            pins: Arc::new(PgPinStore::new(pool.clone())),
            prompts: Arc::new(PgPromptStore::new(pool.clone())),
            tools: Arc::new(PgToolServerStore::new(pool.clone())),
        }),
        jwt_secret: cfg.jwt_secret.clone(),
        default_user_role: cfg.default_user_role.clone(),
        signup_enabled: Arc::new(std::sync::atomic::AtomicBool::new(cfg.enable_signup)),
        openai_provider,
        ollama_provider: Some(ollama),
    };

    let router = build_router(state);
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
