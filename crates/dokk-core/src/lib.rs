//! dokk-core — the `UniFFI` boundary between the Rust core and native `SwiftUI`.
//!
//! Exposes only flat, Swift-friendly records (`DokkChat`, `DokkMessage`,
//! `DokkModel`, `DokkController`). All `Open WebUI` DAG flattening happens in
//! `dokk-owui` before types cross this boundary — a HashMap-keyed DAG, an
//! async generic, or an `OwuiError` never appears on the `UniFFI` surface
//! (SPEC.md bans "async or generic types crossing the FFI": flat data only).
//!
//! Design decisions encoded here:
//! - Timestamps keep their wire units behind unit-explicit field names:
//!   `DokkMessage.timestamp_unix_s` (message-level, seconds) and
//!   `DokkChat.updated_at_unix_ms` (chat-level, milliseconds) — rule 1.
//! - `DokkController::send_message` runs the rule-3 completion (mandatory
//!   `chat_id` / `id` / `session_id` / `stream`) over the buffered HTTP
//!   transport and returns the final assembled text; incremental
//!   streaming-over-FFI is Milestone 2 and will ride `dokk-owui::realtime`.
//!   Placeholder not-implemented errors map to a dedicated
//!   `DokkError::Unimplemented` variant so Swift can distinguish "not wired
//!   yet" from a genuine network failure.

// `UniFFI` 0.33 proc-macro scaffolding generates safe Rust (`#[unsafe(no_mangle)]`
// attributes are 2024-edition syntax, not unsafe blocks). Verified:
// `cargo check -p dokk-core` compiles with the workspace `unsafe_code = "deny"`
// in force; no allow-annotation is needed at the include site.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

uniffi::setup_scaffolding!();

use std::future::Future;
use std::sync::Arc;

use dokk_owui::{
    AuthSource, ChatMessage as OwuiChatMessage, CompletionRequest, OwuiClient, OwuiError, Role,
    Transport,
};
use futures::TryStreamExt as _;

/// A model row for `SwiftUI` pickers.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkModel {
    /// Model id (wire `id`).
    pub id: String,
    /// Display name (wire `name`, falling back to `id`).
    pub name: String,
}

/// A chat list row.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkChat {
    /// Chat uuid.
    pub id: String,
    /// Chat title (`"Untitled"` when empty).
    pub title: String,
    /// Unix **milliseconds** (chat-level timestamps are ms — rule 1).
    pub updated_at_unix_ms: i64,
}

/// One flattened message on the active branch, root-first.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkMessage {
    /// Message uuid.
    pub id: String,
    /// `"user"` / `"assistant"` / `"system"`.
    pub role: String,
    /// Full message text.
    pub content: String,
    /// Unix **seconds** (message-level timestamps are seconds — rule 1).
    pub timestamp_unix_s: i64,
    /// Model that produced an assistant message, when known.
    pub model: Option<String>,
}

/// Errors surfaced to Swift. Flat enum per the `UniFFI` contract; the original
/// `OwuiError` detail is logged via `tracing` before conversion.
#[derive(uniffi::Error, Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DokkError {
    /// The controller has no valid server URL and/or credential.
    #[error("dokk is not configured (missing server URL or credential)")]
    NotConfigured,
    /// The credential was rejected (HTTP 401/403) or the auth flow failed.
    #[error("authentication failed")]
    Auth,
    /// Transport-level failure.
    #[error("network failure")]
    Network,
    /// Server answered with a non-success HTTP status.
    #[error("server error (HTTP {status})")]
    Server {
        /// HTTP status code.
        status: u16,
    },
    /// A response did not match the versioned contract.
    #[error("failed to decode a server response")]
    Decode,
    /// A capability the Rust core has not implemented yet (e.g. realtime
    /// socket.io streaming, which lands in M1/M2). Carries a hint.
    #[error("not implemented: {hint}")]
    Unimplemented {
        /// What is missing and when it lands.
        hint: String,
    },
}

impl From<OwuiError> for DokkError {
    fn from(err: OwuiError) -> Self {
        match err {
            OwuiError::NotConfigured(msg) => {
                tracing::warn!(%msg, "owui not configured");
                Self::NotConfigured
            }
            OwuiError::Auth(msg) => {
                tracing::warn!(%msg, "owui auth error");
                Self::Auth
            }
            OwuiError::Network(msg) => {
                tracing::warn!(%msg, "owui network error");
                Self::Network
            }
            OwuiError::Http {
                status,
                body_snippet,
            } => {
                tracing::warn!(status, %body_snippet, "owui http error");
                if status == 401 || status == 403 {
                    Self::Auth
                } else {
                    Self::Server { status }
                }
            }
            OwuiError::Decode(msg) => {
                tracing::warn!(%msg, "owui decode error");
                Self::Decode
            }
            OwuiError::HistoryCycle(id) => {
                tracing::warn!(%id, "corrupt chat DAG from server");
                Self::Decode
            }
            OwuiError::InvalidInput(msg) => {
                tracing::warn!(%msg, "owui invalid input");
                Self::Decode
            }
            OwuiError::NotImplemented(hint) => Self::Unimplemented { hint },
        }
    }
}

/// The service object `SwiftUI` holds (exported to Swift as `DokkController`).
#[derive(uniffi::Object, Debug)]
pub struct DokkController {
    inner: Result<OwuiState, DokkError>,
}

#[derive(Debug)]
struct OwuiState {
    client: OwuiClient,
    runtime: tokio::runtime::Handle,
    session_id: String,
}

/// One process-wide tokio runtime for all `UniFFI` traffic.
///
/// `UniFFI` async methods are polled from foreign (Swift) threads that have no
/// tokio context, so reqwest needs a reactor we own. A *shared, never-dropped*
/// runtime avoids the "cannot drop a runtime in a non-blocking context"
/// panic when Swift releases its `DokkController` from an async thread.
fn shared_runtime() -> &'static tokio::runtime::Runtime {
    static RT: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("dokk-core-io")
            .enable_all()
            .build()
            .expect("dokk-core runtime init")
    })
}

#[uniffi::export]
impl DokkController {
    /// Build a controller for `server_url` with an `sk-...` API key.
    ///
    /// Configuration problems (bad URL, missing key) do not fail here; they
    /// surface as `DokkError::NotConfigured` on the first method call, which
    /// keeps the constructor infallible for Swift.
    #[uniffi::constructor]
    // UniFFI's Swift signature requires owned `String` parameters, so the
    // by-value argument is the contract, not an oversight.
    #[allow(clippy::needless_pass_by_value)]
    #[must_use]
    pub fn new(server_url: String, api_key: Option<String>) -> Arc<Self> {
        Arc::new(Self {
            inner: build_state(&server_url, api_key),
        })
    }

    /// `GET /api/v1/models`.
    ///
    /// # Errors
    ///
    /// See [`DokkError`]: `NotConfigured`, `Auth`, `Network`, `Server`, `Decode`.
    pub async fn list_models(&self) -> Result<Vec<DokkModel>, DokkError> {
        let models = self
            .dispatch(|client| async move { client.list_models().await })
            .await?;
        Ok(models.iter().map(map_model).collect())
    }

    /// `GET /api/v1/chats/`.
    ///
    /// # Errors
    ///
    /// See [`DokkError`].
    pub async fn list_chats(&self) -> Result<Vec<DokkChat>, DokkError> {
        let chats = self
            .dispatch(|client| async move { client.list_chats().await })
            .await?;
        Ok(chats.iter().map(map_chat).collect())
    }

    /// `GET /api/v1/chats/{id}` followed by rule-1 flattening. The DAG never
    /// crosses the FFI — only this root-first `Vec`.
    ///
    /// # Errors
    ///
    /// See [`DokkError`]; a corrupt DAG maps to `Decode`.
    pub async fn chat_messages(&self, chat_id: String) -> Result<Vec<DokkMessage>, DokkError> {
        let msgs = self
            .dispatch(move |client| async move { client.chat_thread(&chat_id).await })
            .await?;
        Ok(msgs.iter().map(map_message).collect())
    }

    /// Rule-3 completion (`chat_id`, fresh request `id`, controller-stable
    /// `session_id`, `stream: true`), returning the final assembled text.
    ///
    /// # Errors
    ///
    /// See [`DokkError`].
    pub async fn send_message(
        &self,
        chat_id: String,
        model_id: String,
        content: String,
    ) -> Result<String, DokkError> {
        let session_id = self.session_id()?.to_string();
        let request_id = uuid::Uuid::new_v4().to_string();
        let req = CompletionRequest::agentic(
            model_id,
            vec![OwuiChatMessage::new(Role::User, content)],
            chat_id,
            request_id,
            session_id,
        );
        self.dispatch(move |client| async move {
            let mut stream = client.stream_completion(req);
            let mut text = String::new();
            while let Some(chunk) = stream.try_next().await? {
                text.push_str(&chunk.delta_text());
            }
            Ok(text)
        })
        .await
    }
}

impl DokkController {
    /// Test/embedding constructor: inject any [`Transport`] (e.g.
    /// [`dokk_owui::MockTransport`]) without `UniFFI`-exporting it.
    ///
    /// # Panics
    ///
    /// If `server_url` cannot be parsed into an `OwuiClient` — test callers
    /// must pass a valid URL.
    #[must_use]
    pub fn with_transport(
        server_url: &str,
        transport: Arc<dyn Transport>,
        auth: AuthSource,
    ) -> Self {
        let runtime = shared_runtime().handle().clone();
        let client =
            OwuiClient::new(server_url, transport, auth).expect("test client config is valid");
        Self {
            inner: Ok(OwuiState {
                client,
                runtime,
                session_id: uuid::Uuid::new_v4().to_string(),
            }),
        }
    }

    fn state(&self) -> Result<&OwuiState, DokkError> {
        self.inner.as_ref().map_err(Clone::clone)
    }

    fn session_id(&self) -> Result<&str, DokkError> {
        Ok(&self.state()?.session_id)
    }

    /// Run a client call on the controller-owned tokio runtime so reqwest
    /// always has a reactor, regardless of which (non-tokio) thread `UniFFI`
    /// polls the async bindings from.
    async fn dispatch<T, Fut>(
        &self,
        f: impl FnOnce(OwuiClient) -> Fut + Send + 'static,
    ) -> Result<T, DokkError>
    where
        T: Send + 'static,
        Fut: Future<Output = Result<T, OwuiError>> + Send + 'static,
    {
        let state = self.state()?;
        let client = state.client.clone();
        state
            .runtime
            .spawn(async move { f(client).await.map_err(DokkError::from) })
            .await
            .map_err(|e| {
                tracing::error!(%e, "dokk-core task panicked or was cancelled");
                DokkError::Network
            })?
    }
}

fn build_state(server_url: &str, api_key: Option<String>) -> Result<OwuiState, DokkError> {
    let key = api_key
        .filter(|k| !k.is_empty())
        .ok_or(DokkError::NotConfigured)?;
    if server_url.is_empty() {
        return Err(DokkError::NotConfigured);
    }
    let runtime = shared_runtime().handle().clone();
    let transport = Arc::new(dokk_owui::transport::HttpTransport::new(server_url)?);
    let client = OwuiClient::new(server_url, transport, AuthSource::ApiKey(key))?;
    Ok(OwuiState {
        client,
        runtime,
        session_id: uuid::Uuid::new_v4().to_string(),
    })
}

// ---------------------------------------------------------------------------
// mappers (dokk-owui → Dokk records live here, never in the owui crate)
// ---------------------------------------------------------------------------

fn map_model(m: &dokk_owui::OwuiModel) -> DokkModel {
    DokkModel {
        id: m.id.clone(),
        name: m.display().to_string(),
    }
}

fn map_chat(c: &dokk_owui::ChatListEntry) -> DokkChat {
    DokkChat {
        id: c.id.clone(),
        title: if c.title.is_empty() {
            "Untitled".to_string()
        } else {
            c.title.clone()
        },
        updated_at_unix_ms: c.updated_at,
    }
}

fn map_message(m: &dokk_owui::RawMessage) -> DokkMessage {
    DokkMessage {
        id: m.id.clone(),
        role: m.role.clone(),
        content: m.content.clone(),
        timestamp_unix_s: m.timestamp,
        model: m.model.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dokk_owui::{HttpMethod, MockTransport};
    use serde_json::json;

    #[test]
    fn unconfigured_controller_errors_without_network() {
        let c = DokkController::new(String::new(), Some("sk-test".into()));
        let rt = tokio::runtime::Runtime::new().unwrap();
        let err = rt.block_on(c.list_models()).unwrap_err();
        assert_eq!(err, DokkError::NotConfigured);
        let err = rt
            .block_on(c.send_message("c".into(), "m".into(), "hi".into()))
            .unwrap_err();
        assert_eq!(err, DokkError::NotConfigured);
    }

    #[test]
    fn missing_api_key_is_not_configured() {
        let c = DokkController::new("https://rocket.test".into(), None);
        let rt = tokio::runtime::Runtime::new().unwrap();
        assert_eq!(
            rt.block_on(c.list_chats()).unwrap_err(),
            DokkError::NotConfigured
        );
        // empty key counts as missing
        let c = DokkController::new("https://rocket.test".into(), Some(String::new()));
        assert_eq!(
            rt.block_on(c.chat_messages("x".into())).unwrap_err(),
            DokkError::NotConfigured
        );
    }

    #[test]
    fn bad_server_url_is_not_configured() {
        let c = DokkController::new("not a url".into(), Some("sk-x".into()));
        let rt = tokio::runtime::Runtime::new().unwrap();
        assert_eq!(
            rt.block_on(c.chat_messages("x".into())).unwrap_err(),
            DokkError::NotConfigured
        );
    }

    #[tokio::test]
    async fn list_models_maps_records() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/models",
            200,
            json!([
                { "id": "qwen4-max", "name": "Qwen4 Max" },
                { "id": "glm-5.4" }
            ]),
        );
        let c = DokkController::with_transport(
            "https://rocket.test",
            mock,
            AuthSource::ApiKey("sk-t".into()),
        );
        let models = c.list_models().await.unwrap();
        assert_eq!(
            models,
            vec![
                DokkModel {
                    id: "qwen4-max".into(),
                    name: "Qwen4 Max".into()
                },
                DokkModel {
                    id: "glm-5.4".into(),
                    name: "glm-5.4".into()
                },
            ]
        );
    }

    #[tokio::test]
    async fn chat_messages_flattens_dag_before_ffi() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/chats/c1",
            200,
            json!({
                "id": "c1",
                "chat": { "history": {
                    "currentId": "b",
                    "messages": {
                        "a": { "id": "a", "parentId": null, "childrenIds": ["b"],
                               "role": "user", "content": "q", "timestamp": 1_700_000_000 },
                        "b": { "id": "b", "parentId": "a", "childrenIds": [],
                               "role": "assistant", "content": "r",
                               "timestamp": 1_700_000_001, "model": "deepseek-v4-pro" }
                    }
                } },
                "timestamp": 1_717_000_000_000_i64
            }),
        );
        let c = DokkController::with_transport(
            "https://rocket.test",
            mock,
            AuthSource::ApiKey("sk-t".into()),
        );
        let msgs = c.chat_messages("c1".into()).await.unwrap();
        assert_eq!(
            msgs,
            vec![
                DokkMessage {
                    id: "a".into(),
                    role: "user".into(),
                    content: "q".into(),
                    timestamp_unix_s: 1_700_000_000,
                    model: None,
                },
                DokkMessage {
                    id: "b".into(),
                    role: "assistant".into(),
                    content: "r".into(),
                    timestamp_unix_s: 1_700_000_001,
                    model: Some("deepseek-v4-pro".into()),
                },
            ]
        );
    }

    #[tokio::test]
    async fn send_message_buffers_rule3_completion() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(
            HttpMethod::Post,
            "/api/chat/completions",
            200,
            "data: {\"choices\":[{\"delta\":{\"content\":\"Str\"}}]}\n\n\
             data: {\"choices\":[{\"delta\":{\"content\":\"eamed!\"}}]}\n\n\
             data: [DONE]\n\n",
        );
        let c = DokkController::with_transport(
            "https://rocket.test",
            mock.clone(),
            AuthSource::ApiKey("sk-t".into()),
        );
        let text = c
            .send_message("chat-9".into(), "qwen3.8-flash".into(), "hi".into())
            .await
            .unwrap();
        assert_eq!(text, "Streamed!");
        // the request body carried the rule-3 quad
        let (_, body) = mock.last_body().unwrap();
        let body = body.expect("POST body");
        assert_eq!(body["chat_id"], "chat-9");
        assert_eq!(body["stream"], true);
        assert!(body["id"].as_str().unwrap().len() >= 36, "uuid v4");
        assert!(body["session_id"].as_str().unwrap().len() >= 36, "uuid v4");
    }

    #[test]
    fn owui_error_mapping() {
        assert_eq!(
            DokkError::from(OwuiError::Http {
                status: 401,
                body_snippet: String::new()
            }),
            DokkError::Auth
        );
        assert_eq!(
            DokkError::from(OwuiError::Http {
                status: 503,
                body_snippet: "down".into()
            }),
            DokkError::Server { status: 503 }
        );
        assert_eq!(
            DokkError::from(OwuiError::NotImplemented("x".into())),
            DokkError::Unimplemented { hint: "x".into() }
        );
        assert_eq!(
            DokkError::from(OwuiError::HistoryCycle("m".into())),
            DokkError::Decode
        );
    }
}
