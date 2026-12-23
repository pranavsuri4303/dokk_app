//! dokk-owui — pure-Rust client for the self-hosted `Open WebUI` `v0.14.3` server.
//!
//! Crate-level rules (see CLAUDE.md):
//! - `#![forbid(unsafe_code)]`
//! - No macOS-only crates: the transport is an async trait so a WASM
//!   implementation can drop in later.
//! - `Open WebUI` chat history is a UUID-keyed DAG (`parentId` / `childrenIds`,
//!   camelCase `history.currentId`). Timestamp units are split and must be
//!   converted explicitly, never guessed by magnitude: message `timestamp` and
//!   the chat-level `updated_at` / `created_at` columns (`ChatDoc`,
//!   `ChatListEntry`; vendor `models/chats.py` uses `int(time.time())`) are
//!   Unix **seconds**; only the nested frontend `chat.timestamp` is Unix
//!   **milliseconds**. Flatten `currentId -> root` here, with unit tests,
//!   before anything crosses `UniFFI`.
//!
//! ## The five contract rules, as encoded in this crate
//!
//! 1. **DAG, not a list** — [`chats`] owns `History`, [`chats::flatten_thread`],
//!    and the exhaustive branch/cycle/orphan tests.
//! 2. **Auth is split** — [`auth`] owns [`AuthSource`]: `sk-...` keys for REST
//!    only; PKCE [`SessionTokens`] for everything realtime. The [`realtime`]
//!    trait accepts `SessionTokens` at the type level.
//! 3. **Server-side agentic loop** — [`completions`] serializes `chat_id`,
//!    `id`, and `stream: true` exactly, plus `session_id` — the socket.io
//!    connection id (`sid`), required whenever a realtime connection exists,
//!    omitted when no socket is connected, never fabricated — and parses
//!    SSE deltas.
//! 4. **The contract file is the truth** — types live in [`resources`] /
//!    [`chats`] with `#[serde(default)]` + "undocumented — do not rely" for
//!    anything beyond the pinned fields.
//! 5. **Subagents are Workspace Models** — no client-side loop exists here;
//!    tool/citation events are modeled in [`realtime`] and rendered upstream.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod auth;
pub mod chats;
pub mod completions;
pub mod error;
pub mod mock;
pub mod realtime;
pub mod resources;
pub mod socketio;
pub mod transport;

pub use auth::{AuthSource, SessionTokens};
pub use chats::{flatten_thread, ChatBody, ChatDoc, History, RawMessage};
pub use completions::{ChatChunk, ChatMessage, CompletionRequest, Role};
pub use error::OwuiError;
pub use mock::MockTransport;
pub use realtime::{EventEnvelope, RealtimeEvent, RealtimeTransport, UnimplementedRealtime};
pub use resources::{
    ChatListEntry, KnowledgeEntry, OwuiAccessGrant, OwuiModel, OwuiModelDetail, OwuiModelUser,
};
pub use socketio::SocketIoRealtime;
pub use transport::{HttpMethod, Transport, TransportRequest, TransportResponse};

use std::sync::Arc;

use url::Url;

/// A resolved `Open WebUI` client: base URL + transport + default credential.
///
/// This is the object `dokk-core` and `dokk-cli` build on. It never holds
/// more than one credential kind; pick `AuthSource::ApiKey` or
/// `AuthSource::Session` per construction (rule 2).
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
    /// Build a client from a server URL string, a transport, and a credential.
    ///
    /// # Errors
    ///
    /// [`OwuiError::NotConfigured`] when `server_url` is not a valid
    /// `http`/`https` URL.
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

    /// The normalized server base URL (no trailing slash).
    #[must_use]
    pub fn server_url(&self) -> &str {
        &self.base
    }

    /// The credential this client presents.
    #[must_use]
    pub fn auth(&self) -> &AuthSource {
        &self.auth
    }

    /// The PKCE **auth-session** row id (vendor `session_id` from
    /// `/api/v1/auths/sessions/requests`), or [`OwuiError::NotConfigured`] for
    /// API-key/anonymous clients.
    ///
    /// This is *not* the completion wire `session_id`: that field is the
    /// socket.io connection id (`sid`), supplied by the caller on
    /// [`CompletionRequest::session_id`] (see [`completions`]). This value is
    /// only useful for auth bookkeeping (session approval URL, refresh slot
    /// key) and as a rule-2 "is this a PKCE session credential" probe.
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

    /// Models domain accessor (`client.models().list()`).
    #[must_use]
    pub fn models(&self) -> resources::ModelsResource {
        resources::ModelsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// Chats domain accessor (`client.chats().list()` / `.get(id)`).
    #[must_use]
    pub fn chats(&self) -> resources::ChatsResource {
        resources::ChatsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// Knowledge domain accessor (`client.knowledge().list()`).
    #[must_use]
    pub fn knowledge(&self) -> resources::KnowledgeResource {
        resources::KnowledgeResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `folders` domain accessor (R6 stub until Lane 1.2).
    #[must_use]
    pub fn folders(&self) -> resources::FoldersResource {
        resources::FoldersResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `pins` domain accessor (R6 stub until Lane 1.2).
    #[must_use]
    pub fn pins(&self) -> resources::PinsResource {
        resources::PinsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `prompts` domain accessor (R6 stub until Wave 2a-1).
    #[must_use]
    pub fn prompts(&self) -> resources::PromptsResource {
        resources::PromptsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `memories` domain accessor (R6 stub until Wave 2a-1).
    #[must_use]
    pub fn memories(&self) -> resources::MemoriesResource {
        resources::MemoriesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `notes` domain accessor (R6 stub until Wave 2a-1).
    #[must_use]
    pub fn notes(&self) -> resources::NotesResource {
        resources::NotesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `files` domain accessor (R6 stub until Wave 2a-1).
    #[must_use]
    pub fn files(&self) -> resources::FilesResource {
        resources::FilesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `search` domain accessor (R6 stub until Wave 2a-1).
    #[must_use]
    pub fn search(&self) -> resources::SearchResource {
        resources::SearchResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `tasks` domain accessor (R6 stub until Wave 2a-2).
    #[must_use]
    pub fn tasks(&self) -> resources::TasksResource {
        resources::TasksResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `utils` domain accessor (R6 stub until Wave 2a-2).
    #[must_use]
    pub fn utils(&self) -> resources::UtilsResource {
        resources::UtilsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `channels` domain accessor (R6 stub until Wave 2b-1).
    #[must_use]
    pub fn channels(&self) -> resources::ChannelsResource {
        resources::ChannelsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `comments` domain accessor (R6 stub until Wave 2b-1).
    #[must_use]
    pub fn comments(&self) -> resources::CommentsResource {
        resources::CommentsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `notifications` domain accessor (R6 stub until Wave 2b-1).
    #[must_use]
    pub fn notifications(&self) -> resources::NotificationsResource {
        resources::NotificationsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `users` domain accessor (R6 stub until Wave 2b-1).
    #[must_use]
    pub fn users(&self) -> resources::UsersResource {
        resources::UsersResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `groups` domain accessor (R6 stub until Wave 2b-1).
    #[must_use]
    pub fn groups(&self) -> resources::GroupsResource {
        resources::GroupsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `teams` domain accessor (R6 stub until Wave 2b-1).
    #[must_use]
    pub fn teams(&self) -> resources::TeamsResource {
        resources::TeamsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `images` domain accessor (R6 stub until Wave 2b-2).
    #[must_use]
    pub fn images(&self) -> resources::ImagesResource {
        resources::ImagesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `audio` domain accessor (R6 stub until Wave 2b-2).
    #[must_use]
    pub fn audio(&self) -> resources::AudioResource {
        resources::AudioResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `videos` domain accessor (R6 stub until Wave 2b-2).
    #[must_use]
    pub fn videos(&self) -> resources::VideosResource {
        resources::VideosResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `artifacts` domain accessor (R6 stub until Wave 2b-2).
    #[must_use]
    pub fn artifacts(&self) -> resources::ArtifactsResource {
        resources::ArtifactsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `canvases` domain accessor (R6 stub until Wave 2b-2).
    #[must_use]
    pub fn canvases(&self) -> resources::CanvasesResource {
        resources::CanvasesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `tools` domain accessor (R6 stub until Wave 2c-1).
    #[must_use]
    pub fn tools(&self) -> resources::ToolsResource {
        resources::ToolsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `mcp` domain accessor (R6 stub until Wave 2c-1).
    #[must_use]
    pub fn mcp(&self) -> resources::McpResource {
        resources::McpResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `skills` domain accessor (R6 stub until Wave 2c-1).
    #[must_use]
    pub fn skills(&self) -> resources::SkillsResource {
        resources::SkillsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `functions` domain accessor (R6 stub until Wave 2c-1).
    #[must_use]
    pub fn functions(&self) -> resources::FunctionsResource {
        resources::FunctionsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `evaluations` domain accessor (R6 stub until Wave 2c-1).
    #[must_use]
    pub fn evaluations(&self) -> resources::EvaluationsResource {
        resources::EvaluationsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `apps` domain accessor (R6 stub until Wave 2c-1).
    #[must_use]
    pub fn apps(&self) -> resources::AppsResource {
        resources::AppsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `automations` domain accessor (R6 stub until Wave 2c-2).
    #[must_use]
    pub fn automations(&self) -> resources::AutomationsResource {
        resources::AutomationsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `calendars` domain accessor (R6 stub until Wave 2c-2).
    #[must_use]
    pub fn calendars(&self) -> resources::CalendarsResource {
        resources::CalendarsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `pipelines` domain accessor (R6 stub until Wave 2c-2).
    #[must_use]
    pub fn pipelines(&self) -> resources::PipelinesResource {
        resources::PipelinesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `system_model` domain accessor (R6 stub until Wave 2c-2).
    #[must_use]
    pub fn system_model(&self) -> resources::SystemModelResource {
        resources::SystemModelResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `templates` domain accessor (R6 stub until Wave 2c-2).
    #[must_use]
    pub fn templates(&self) -> resources::TemplatesResource {
        resources::TemplatesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `sessions` domain accessor (R6 stub until Wave 2c-2).
    #[must_use]
    pub fn sessions(&self) -> resources::SessionsResource {
        resources::SessionsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `configs` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn configs(&self) -> resources::ConfigsResource {
        resources::ConfigsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `activity` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn activity(&self) -> resources::ActivityResource {
        resources::ActivityResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `mfa` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn mfa(&self) -> resources::MfaResource {
        resources::MfaResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `machines` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn machines(&self) -> resources::MachinesResource {
        resources::MachinesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `runtimes` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn runtimes(&self) -> resources::RuntimesResource {
        resources::RuntimesResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `tether` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn tether(&self) -> resources::TetherResource {
        resources::TetherResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `health` domain accessor (R6 stub until Wave 2c-3). Named
    /// `health_domain` because [`OwuiClient::health`] is the existing
    /// unauthenticated operational probe used by `dokk status`.
    #[must_use]
    pub fn health_domain(&self) -> resources::HealthResource {
        resources::HealthResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `analytics` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn analytics(&self) -> resources::AnalyticsResource {
        resources::AnalyticsResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `scim` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn scim(&self) -> resources::ScimResource {
        resources::ScimResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `saml` domain accessor (R6 stub until Wave 2c-3).
    #[must_use]
    pub fn saml(&self) -> resources::SamlResource {
        resources::SamlResource::new(self.transport.clone(), self.auth.clone())
    }

    /// `GET /api/v1/auths/` — identity probe used by `dokk status`.
    ///
    /// The identity payload beyond `id` is not pinned by the contract, so the
    /// raw JSON is surfaced instead of inventing fields (rule 4).
    ///
    /// # Errors
    ///
    /// Transport/HTTP/decode errors.
    pub async fn whoami(&self) -> Result<serde_json::Value, OwuiError> {
        let resp = self
            .transport
            .request(TransportRequest::get("/api/v1/auths/", self.auth.clone()))
            .await?;
        resp.json()
    }

    /// `GET /health` — reachability probe that needs no credentials.
    ///
    /// # Errors
    ///
    /// Transport/HTTP errors.
    pub async fn health(&self) -> Result<String, OwuiError> {
        let resp = self
            .transport
            .request(TransportRequest::get("/health", AuthSource::Anonymous))
            .await?;
        Ok(resp.text())
    }

    /// Delegate to [`resources::ModelsResource::list`].
    ///
    /// # Errors
    ///
    /// As documented there.
    pub async fn list_models(&self) -> Result<Vec<OwuiModel>, OwuiError> {
        self.models().list().await
    }

    /// Delegate to [`resources::ChatsResource::list`].
    ///
    /// # Errors
    ///
    /// As documented there.
    pub async fn list_chats(&self) -> Result<Vec<ChatListEntry>, OwuiError> {
        self.chats().list().await
    }

    /// Delegate to [`resources::ChatsResource::list_page`].
    ///
    /// # Errors
    ///
    /// As documented there.
    pub async fn list_chats_page(
        &self,
        page: Option<u32>,
        limit: Option<u32>,
    ) -> Result<Vec<ChatListEntry>, OwuiError> {
        self.chats().list_page(page, limit).await
    }

    /// Delegate to [`resources::ChatsResource::get`].
    ///
    /// # Errors
    ///
    /// As documented there.
    pub async fn get_chat(&self, chat_id: &str) -> Result<ChatDoc, OwuiError> {
        self.chats().get(chat_id).await
    }

    /// Fetch a chat and flatten its active branch (rule 1 — flattened before
    /// anything crosses `UniFFI`).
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
    ///
    /// # Errors
    ///
    /// As documented there.
    pub async fn list_knowledge(&self) -> Result<Vec<KnowledgeEntry>, OwuiError> {
        self.knowledge().list().await
    }

    /// Stream a completion (rule 3 body guarantees live in [`completions`]).
    ///
    /// Requires a PKCE [`AuthSource::Session`]; API-key-only clients get a
    /// single [`OwuiError::NotConfigured`] item without any transport call.
    /// The credential authorizes the request only; the wire `session_id` is
    /// whatever socket.io `sid` the caller put on
    /// [`CompletionRequest::session_id`] (`None` → omitted, as vendor does
    /// while disconnected).
    pub fn stream_completion(
        &self,
        req: CompletionRequest,
    ) -> futures::stream::BoxStream<'static, Result<ChatChunk, OwuiError>> {
        completions::stream_sse(self.transport.clone(), self.auth.clone(), req)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::SessionTokens;
    use crate::transport::HttpMethod;
    use futures::StreamExt as _;
    use serde_json::json;

    const CHAT_UUID: &str = "11111111-2222-4333-8444-555555555555";
    const SESSION_UUID: &str = "22222222-3333-4444-8555-666666666666";
    /// Synthetic socket.io connection id — deliberately not a UUID, to make
    /// any confusion with the PKCE auth-session id visible.
    const SOCKET_SID: &str = "sid-xK9pQ2mN7vR4tL8w";

    fn client_with(mock: Arc<MockTransport>) -> OwuiClient {
        OwuiClient::new(
            "https://rocket.test:8443/",
            mock,
            AuthSource::ApiKey("sk-test".into()),
        )
        .unwrap()
    }

    fn session_client_with(mock: Arc<MockTransport>) -> OwuiClient {
        OwuiClient::new(
            "https://rocket.test:8443/",
            mock,
            AuthSource::Session(SessionTokens {
                session_id: SESSION_UUID.into(),
                access_token: "access-token".into(),
                refresh_token: None,
                expires_at_unix_ms: i64::MAX,
                refresh_expires_at_unix_ms: i64::MAX,
            }),
        )
        .unwrap()
    }

    #[test]
    fn client_normalizes_base_url() {
        let c = client_with(Arc::new(MockTransport::new()));
        assert_eq!(c.server_url(), "https://rocket.test:8443");
        let c = OwuiClient::new(
            "https://x.test/base/",
            Arc::new(MockTransport::new()),
            AuthSource::Anonymous,
        )
        .unwrap();
        assert_eq!(c.server_url(), "https://x.test/base");
    }

    #[test]
    fn client_rejects_bad_urls() {
        assert!(OwuiClient::new(
            "ws://x",
            Arc::new(MockTransport::new()),
            AuthSource::Anonymous
        )
        .is_err());
    }

    #[tokio::test]
    async fn chat_thread_flattens_over_transport() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/chats/{CHAT_UUID}"),
            200,
            json!({
                "id": CHAT_UUID,
                "chat": {
                    "history": {
                        "currentId": "b",
                        "messages": {
                            "a": { "id": "a", "parentId": null, "childrenIds": ["b"],
                                   "role": "user", "content": "q", "timestamp": 5 },
                            "b": { "id": "b", "parentId": "a", "childrenIds": [],
                                   "role": "assistant", "content": "r", "timestamp": 6 }
                        }
                    }
                },
                "updated_at": 5000,
                "created_at": 4000
            }),
        );
        let client = client_with(mock);
        let thread = client.chat_thread(CHAT_UUID).await.unwrap();
        assert_eq!(
            thread.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            vec!["a", "b"]
        );
    }

    #[tokio::test]
    async fn stream_completion_end_to_end_offline() {
        let mock = Arc::new(MockTransport::new());
        // Scripted chunked stream (A20): the first JSON token is split
        // across the chunk boundary.
        mock.canned_stream(
            HttpMethod::Post,
            completions::COMPLETIONS_PATH,
            200,
            vec![
                b"data: {\"choices\":[{\"delta\":{\"content\":\"He".to_vec(),
                b"y\"}}]}\n\ndata: [DONE]\n\n".to_vec(),
            ],
        );
        let client = session_client_with(mock.clone());
        let req = CompletionRequest::agentic(
            "qwen3.8-flash",
            vec![ChatMessage::new(Role::User, "hi")],
            CHAT_UUID,
            "r1",
            // Caller-supplied socket.io sid (Lane 1.1 will fill this from
            // the realtime client); the PKCE auth-session id must never be
            // substituted here.
            Some(SOCKET_SID.into()),
        );
        let text: String = client
            .stream_completion(req)
            .map(|r| r.expect("chunks decode").delta_text())
            .collect::<Vec<_>>()
            .await
            .concat();
        assert_eq!(text, "Hey");
        // rule 3 quad went over the wire (mock recorded the body):
        let (path, body) = mock.last_body().unwrap();
        assert_eq!(path, completions::COMPLETIONS_PATH);
        let body = body.unwrap();
        assert_eq!(body["chat_id"], CHAT_UUID);
        assert_eq!(body["id"], "r1");
        assert_eq!(body["session_id"], SOCKET_SID);
        assert_ne!(body["session_id"], SESSION_UUID);
        assert_eq!(body["stream"], true);
    }

    #[tokio::test]
    async fn api_key_client_completion_errors_without_transport_call() {
        let mock = Arc::new(MockTransport::new());
        let client = client_with(mock.clone());
        let req = CompletionRequest::agentic(
            "qwen3.8-flash",
            vec![ChatMessage::new(Role::User, "hi")],
            CHAT_UUID,
            "r1",
            None,
        );
        let items: Vec<_> = client.stream_completion(req).collect().await;
        assert_eq!(items.len(), 1);
        assert!(matches!(
            &items[0],
            Err(OwuiError::NotConfigured(m)) if m.contains("PKCE session required — run dokk login")
        ));
        assert_eq!(mock.call_count(), 0);
    }

    #[tokio::test]
    async fn whoami_returns_identity_json() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/auths/",
            200,
            json!({ "id": "u1", "name": "Pranav", "email": "p@example.test" }),
        );
        let me = client_with(mock).whoami().await.unwrap();
        assert_eq!(me["id"], "u1");
        assert_eq!(me["name"], "Pranav");
    }

    #[tokio::test]
    async fn domain_accessors_delegate_to_resources() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            resources::MODELS_PATH,
            200,
            json!({ "data": [{ "id": "qwen3.8-flash", "name": "Flash" }] }),
        );
        mock.canned(HttpMethod::Get, resources::CHATS_PATH, 200, json!([]));
        mock.canned(
            HttpMethod::Get,
            resources::KNOWLEDGE_PATH,
            200,
            json!({ "items": [], "total": 0 }),
        );
        let client = client_with(mock.clone());
        assert_eq!(client.models().list().await.unwrap()[0].id, "qwen3.8-flash");
        assert_eq!(client.chats().list().await.unwrap().len(), 0);
        assert_eq!(client.knowledge().list().await.unwrap().len(), 0);
        assert_eq!(mock.call_count(), 3);
    }

    #[tokio::test]
    async fn health_probe_uses_anonymous_auth() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(HttpMethod::Get, "/health", 200, "ok");
        let text = client_with(mock.clone()).health().await.unwrap();
        assert_eq!(text, "ok");
        assert_eq!(mock.calls()[0].auth, mock::AuthKind::Anonymous);
    }
}
