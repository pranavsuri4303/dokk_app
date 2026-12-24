//! `OwuiClient` — resolved `Open WebUI` client (base URL + transport + credential).

mod accessors;

use std::sync::Arc;

use url::Url;

use crate::auth::AuthSource;
use crate::chats::{flatten_thread, ChatDoc, RawMessage};
use crate::completions::{ChatChunk, CompletionRequest};
use crate::error::OwuiError;
use crate::resources::{ChatListEntry, KnowledgeEntry, OwuiModel};
use crate::transport::{Transport, TransportRequest};

/// A resolved `Open WebUI` client. Pick `AuthSource::ApiKey` or `Session` (rule 2).
#[derive(Clone)]
pub struct OwuiClient {
    base: String,
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl std::fmt::Debug for OwuiClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OwuiClient")
            .field("base", &self.base.as_str())
            .field("auth", &self.auth.describe())
            .finish_non_exhaustive()
    }
}

impl OwuiClient {
    /// Build a client from a server URL, transport, and credential.
    ///
    /// # Errors
    ///
    /// [`OwuiError::NotConfigured`] on invalid/missing `http`/`https` URL.
    pub fn new(
        server_url: &str,
        transport: Arc<dyn Transport>,
        auth: AuthSource,
    ) -> Result<Self, OwuiError> {
        let parsed = Url::parse(server_url)
            .map_err(|e| OwuiError::NotConfigured(format!("invalid server URL: {e}")))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(OwuiError::NotConfigured(format!(
                "unsupported URL scheme `{}`",
                parsed.scheme()
            )));
        }
        let mut base = parsed.as_str().to_string();
        while base.ends_with('/') {
            base.pop();
        }
        Ok(Self {
            base,
            transport,
            auth,
        })
    }

    /// Normalized server base URL (no trailing slash).
    #[must_use]
    pub fn server_url(&self) -> &str {
        &self.base
    }

    /// The credential this client presents.
    #[must_use]
    pub fn auth(&self) -> &AuthSource {
        &self.auth
    }

    /// The PKCE auth-session row id, or [`OwuiError::NotConfigured`] for
    /// API-key/anonymous clients. Not the completion wire `session_id`.
    ///
    /// # Errors
    ///
    /// [`OwuiError::NotConfigured`] when no PKCE session is present.
    pub fn session_id(&self) -> Result<&str, OwuiError> {
        self.auth.session_id()
    }

    /// Shared transport handle.
    #[must_use]
    pub fn transport(&self) -> &Arc<dyn Transport> {
        &self.transport
    }

    /// `GET /api/v1/auths/` — identity probe used by `dokk status`.
    /// The raw JSON is surfaced instead of inventing fields (rule 4).
    /// # Errors
    /// Transport/HTTP/decode errors.
    pub async fn whoami(&self) -> Result<serde_json::Value, OwuiError> {
        let resp = self
            .transport
            .request(TransportRequest::get("/api/v1/auths/", self.auth.clone()))
            .await?;
        resp.json()
    }

    /// `GET /health` — reachability probe, no credentials needed.
    /// # Errors
    /// Transport/HTTP errors.
    pub async fn health(&self) -> Result<String, OwuiError> {
        let resp = self
            .transport
            .request(TransportRequest::get("/health", AuthSource::Anonymous))
            .await?;
        Ok(resp.text())
    }

    /// Delegate to [`resources::ModelsResource::list`].
    /// # Errors
    /// As documented there.
    pub async fn list_models(&self) -> Result<Vec<OwuiModel>, OwuiError> {
        self.models().list().await
    }

    /// Delegate to [`resources::ChatsResource::list`].
    /// # Errors
    /// As documented there.
    pub async fn list_chats(&self) -> Result<Vec<ChatListEntry>, OwuiError> {
        self.chats().list().await
    }

    /// Delegate to [`resources::ChatsResource::list_page`].
    /// # Errors
    /// As documented there.
    pub async fn list_chats_page(
        &self,
        page: Option<u32>,
        limit: Option<u32>,
    ) -> Result<Vec<ChatListEntry>, OwuiError> {
        self.chats().list_page(page, limit).await
    }

    /// Delegate to [`resources::ChatsResource::get`].
    /// # Errors
    /// As documented there.
    pub async fn get_chat(&self, chat_id: &str) -> Result<ChatDoc, OwuiError> {
        self.chats().get(chat_id).await
    }

    /// Fetch a chat and flatten its active branch (rule 1).
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] if the chat is missing, [`OwuiError::HistoryCycle`]
    /// on a corrupt DAG.
    pub async fn chat_thread(&self, chat_id: &str) -> Result<Vec<RawMessage>, OwuiError> {
        let doc = self.get_chat(chat_id).await?;
        match doc.history() {
            Some(h) => flatten_thread(h),
            None => Ok(Vec::new()),
        }
    }

    /// Delegate to [`resources::KnowledgeResource::list`].
    /// # Errors
    /// As documented there.
    pub async fn list_knowledge(&self) -> Result<Vec<KnowledgeEntry>, OwuiError> {
        self.knowledge().list().await
    }

    /// Stream a completion. Requires a PKCE session; API-key clients get
    /// [`OwuiError::NotConfigured`] without any transport call.
    pub fn stream_completion(
        &self,
        req: CompletionRequest,
    ) -> futures::stream::BoxStream<'static, Result<ChatChunk, OwuiError>> {
        crate::completions::stream_sse(self.transport.clone(), self.auth.clone(), req)
    }
}
