//! Read-only resources: models, chats, knowledge bases.
//!
//! Rule 4: `/openapi.json` is disabled on rocket-server, so
//! `docs/api/openapi-subset.json` is the whole truth. Fields the contract
//! pins down are required; everything else is `#[serde(default)]` with an
//! "undocumented — do not rely" note. Nothing here invents required fields.

use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::chats::ChatDoc;
use crate::error::OwuiError;
use crate::transport::{Transport, TransportRequest};

/// Path to the model catalog.
pub const MODELS_PATH: &str = "/api/v1/models";
/// Path to the chat list (trailing slash is significant on this router).
pub const CHATS_PATH: &str = "/api/v1/chats/";
/// Path to the knowledge-base list.
pub const KNOWLEDGE_PATH: &str = "/api/v1/knowledge/";

/// A model served by rocket-server (heavy + fast/subagent ids per CLAUDE.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwuiModel {
    /// Model id used in completion requests.
    pub id: String,
    /// Display name (`id` fallback when the server omits one).
    #[serde(default)]
    pub name: String,
    /// Owner field (undocumented — do not rely).
    #[serde(default)]
    pub owned_by: Option<String>,
    /// Rich metadata blob (undocumented — do not rely).
    #[serde(default)]
    pub info: Option<serde_json::Value>,
}

impl OwuiModel {
    /// Display name, falling back to the id.
    #[must_use]
    pub fn display(&self) -> &str {
        if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        }
    }
}

/// Row of `GET /api/v1/chats/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatListEntry {
    /// Chat uuid.
    pub id: String,
    /// Chat title (`""` when untitled; undocumented optionality — do not rely).
    #[serde(default)]
    pub title: String,
    /// Unix **milliseconds** (chat-level timestamps are ms — rule 1).
    /// Accepts both wire spellings; `0` when absent (undocumented — do not rely).
    #[serde(default, alias = "updatedAt")]
    pub updated_at: i64,
    /// Last-used model id (undocumented — do not rely).
    #[serde(default)]
    pub model: Option<String>,
}

/// Row of `GET /api/v1/knowledge/` (RAG / Knowledge Bases are server-owned).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeEntry {
    /// Knowledge-base uuid.
    pub id: String,
    /// Human-readable name (undocumented optionality — do not rely).
    #[serde(default)]
    pub name: String,
    /// Description text (undocumented — do not rely).
    #[serde(default)]
    pub description: Option<String>,
}

/// `GET /api/v1/models`.
pub struct ModelsResource;

impl ModelsResource {
    /// List all models the server exposes to this credential.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn list(
        transport: &dyn Transport,
        auth: &AuthSource,
    ) -> Result<Vec<OwuiModel>, OwuiError> {
        let resp = transport
            .request(TransportRequest::get(MODELS_PATH, auth.clone()))
            .await?;
        resp.json()
    }
}

/// `GET /api/v1/chats/` and `GET /api/v1/chats/{id}`.
pub struct ChatsResource;

impl ChatsResource {
    /// List chat summaries (no history payload).
    ///
    /// # Errors
    ///
    /// As [`ModelsResource::list`].
    pub async fn list(
        transport: &dyn Transport,
        auth: &AuthSource,
    ) -> Result<Vec<ChatListEntry>, OwuiError> {
        let resp = transport
            .request(TransportRequest::get(CHATS_PATH, auth.clone()))
            .await?;
        resp.json()
    }

    /// Fetch a full chat document, DAG included.
    ///
    /// # Errors
    ///
    /// As [`ModelsResource::list`].
    pub async fn get(
        transport: &dyn Transport,
        auth: &AuthSource,
        chat_id: &str,
    ) -> Result<ChatDoc, OwuiError> {
        let resp = transport
            .request(TransportRequest::get(
                format!("/api/v1/chats/{chat_id}"),
                auth.clone(),
            ))
            .await?;
        resp.json()
    }
}

/// `GET /api/v1/knowledge/`.
pub struct KnowledgeResource;

impl KnowledgeResource {
    /// List knowledge bases visible to this credential.
    ///
    /// # Errors
    ///
    /// As [`ModelsResource::list`].
    pub async fn list(
        transport: &dyn Transport,
        auth: &AuthSource,
    ) -> Result<Vec<KnowledgeEntry>, OwuiError> {
        let resp = transport
            .request(TransportRequest::get(KNOWLEDGE_PATH, auth.clone()))
            .await?;
        resp.json()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockTransport;
    use serde_json::json;

    #[tokio::test]
    async fn models_list_decodes_catalog() {
        let mock = MockTransport::new();
        mock.canned(
            crate::transport::HttpMethod::Get,
            MODELS_PATH,
            200,
            json!([
                { "id": "qwen4-max", "name": "Qwen4 Max", "owned_by": "me", "info": {"meta": {}} },
                { "id": "qwen3.8-flash" }
            ]),
        );
        let models = ModelsResource::list(&mock, &AuthSource::ApiKey("sk-x".into()))
            .await
            .unwrap();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "qwen4-max");
        assert_eq!(models[0].owned_by.as_deref(), Some("me"));
        assert_eq!(models[1].display(), "qwen3.8-flash"); // name fallback
        assert_eq!(mock.call_count(), 1);
    }

    #[tokio::test]
    async fn chats_list_accepts_both_timestamp_spellings() {
        let mock = MockTransport::new();
        mock.canned(
            crate::transport::HttpMethod::Get,
            CHATS_PATH,
            200,
            json!([
                { "id": "c1", "title": "A", "updated_at": 1_717_000_000_123_i64 },
                { "id": "c2", "title": "B", "updatedAt": 1_717_000_000_456_i64, "model": "qwen3.6-flash" }
            ]),
        );
        let chats = ChatsResource::list(&mock, &AuthSource::Anonymous)
            .await
            .unwrap();
        assert_eq!(chats[0].updated_at, 1_717_000_000_123);
        assert_eq!(chats[1].updated_at, 1_717_000_000_456);
        assert_eq!(chats[1].model.as_deref(), Some("qwen3.6-flash"));
    }

    #[tokio::test]
    async fn chats_get_returns_full_dag() {
        let mock = MockTransport::new();
        mock.canned(
            crate::transport::HttpMethod::Get,
            "/api/v1/chats/c1",
            200,
            json!({
                "id": "c1",
                "chat": {
                    "history": {
                        "currentId": "m2",
                        "messages": {
                            "m1": { "id": "m1", "parentId": null, "childrenIds": ["m2"],
                                    "role": "user", "content": "hi", "timestamp": 100 },
                            "m2": { "id": "m2", "parentId": "m1", "childrenIds": [],
                                    "role": "assistant", "content": "hello", "timestamp": 101,
                                    "model": "deepseek-v4-pro" }
                        }
                    }
                },
                "timestamp": 1_717_000_000_000_i64
            }),
        );
        let doc = ChatsResource::get(&mock, &AuthSource::Anonymous, "c1")
            .await
            .unwrap();
        let flat = crate::chats::flatten_thread(doc.history().unwrap()).unwrap();
        assert_eq!(flat.len(), 2);
        assert_eq!(flat[1].model.as_deref(), Some("deepseek-v4-pro"));
        // chat-level ms vs message-level seconds — both kept distinct
        assert!(doc.timestamp > 1_000_000_000_000);
        assert!(flat[0].timestamp < 1_000_000_000_000);
    }

    #[tokio::test]
    async fn knowledge_list_decodes_minimal_shape() {
        let mock = MockTransport::new();
        mock.canned(
            crate::transport::HttpMethod::Get,
            KNOWLEDGE_PATH,
            200,
            json!([{ "id": "kb1", "name": "Docs" }]),
        );
        let kbs = KnowledgeResource::list(&mock, &AuthSource::Anonymous)
            .await
            .unwrap();
        assert_eq!(kbs[0].name, "Docs");
        assert_eq!(kbs[0].description, None);
    }

    #[tokio::test]
    async fn http_error_propagates_from_resource() {
        let mock = MockTransport::new();
        mock.canned(
            crate::transport::HttpMethod::Get,
            MODELS_PATH,
            401,
            json!({ "detail": "Not authenticated" }),
        );
        let err = ModelsResource::list(&mock, &AuthSource::ApiKey("sk-bad".into()))
            .await
            .unwrap_err();
        assert!(matches!(err, OwuiError::Http { status: 401, .. }));
        assert_eq!(mock.call_count(), 1);
    }
}
