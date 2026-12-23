//! Read-only resources: models, chats, knowledge bases.
//!
//! Rule 4: `/openapi.json` is disabled on rocket-server, so the versioned
//! contract and the vendored server source are the truth. Fields modeled here
//! are the vendor-verified wire fields; anything else is ignored by serde.

use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::chats::ChatDoc;
use crate::error::OwuiError;
use crate::transport::{encode_path_segment, validate_uuid, Transport, TransportRequest};

/// Path to the model catalog (vendor `main.py` compatibility route
/// `GET /api/v1/models` — no trailing slash).
pub const MODELS_PATH: &str = "/api/v1/models";
/// Path to the chat list (vendor `routers/chats.py` `GET /` under
/// `/api/v1/chats`).
pub const CHATS_PATH: &str = "/api/v1/chats/";
/// Path to the knowledge-base list (vendor `routers/knowledge.py` `GET /`
/// under `/api/v1/knowledge`).
pub const KNOWLEDGE_PATH: &str = "/api/v1/knowledge/";

/// Nested `info` payload of a vendor model dict (Workspace Models carry
/// `base_model_id`, `meta`, and `params` here; `utils/models.py:270-297`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInfo {
    /// Underlying base model id for Workspace Models.
    #[serde(default)]
    pub base_model_id: Option<String>,
    /// Model metadata blob.
    #[serde(default)]
    pub meta: Option<serde_json::Value>,
    /// Model generation params blob.
    #[serde(default)]
    pub params: Option<serde_json::Value>,
}

/// A model served by rocket-server (heavy + fast/subagent ids per CLAUDE.md).
///
/// Vendor-present top-level model dict fields (`utils/models.py`,
/// `functions.py:114-149`); `owned_by` is a real vendor field (`"openai"`,
/// `"ollama"`, `"router"`, ...), not an ignored extra.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwuiModel {
    /// Model id used in completion requests.
    pub id: String,
    /// Display name (`id` fallback when the server omits one).
    #[serde(default)]
    pub name: String,
    /// Owning backend provider (`"openai"`, `"ollama"`, ...).
    #[serde(default)]
    pub owned_by: Option<String>,
    /// Wire object marker (`"model"`).
    #[serde(default)]
    pub object: Option<String>,
    /// Creation timestamp (vendor `created`, Unix seconds).
    #[serde(default)]
    pub created: Option<i64>,
    /// Rich Workspace Model payload (vendor `info`), when present.
    #[serde(default)]
    pub info: Option<ModelInfo>,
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

    /// Underlying base model id from the nested `info` object, if any.
    #[must_use]
    pub fn base_model_id(&self) -> Option<&str> {
        self.info
            .as_ref()
            .and_then(|info| info.base_model_id.as_deref())
    }
}

/// Row of `GET /api/v1/chats/` — vendor `ChatTitleIdResponse`
/// (`models/chats.py:372-384`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatListEntry {
    /// Chat uuid.
    pub id: String,
    /// Chat title (`""` when absent).
    #[serde(default)]
    pub title: String,
    /// Unix **seconds** (vendor `updated_at = int(time.time())`). Convert to
    /// milliseconds explicitly at the FFI boundary.
    #[serde(default)]
    pub updated_at: i64,
    /// Unix **seconds** (vendor `created_at = int(time.time())`).
    #[serde(default)]
    pub created_at: i64,
    /// Unix **seconds** last-read marker, when present.
    #[serde(default)]
    pub last_read_at: Option<i64>,
    /// Optional message snippet.
    #[serde(default)]
    pub snippet: Option<String>,
    /// Whether an active run exists for this chat.
    #[serde(default)]
    pub active: bool,
    /// Whether the chat is pending approval.
    #[serde(default)]
    pub pending_approval: bool,
    /// Whether the chat is archived.
    #[serde(default)]
    pub archived: bool,
}

/// Row of `GET /api/v1/knowledge/` — vendor `KnowledgeModel` fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeEntry {
    /// Knowledge-base uuid.
    pub id: String,
    /// Human-readable name.
    #[serde(default)]
    pub name: String,
    /// Description text.
    #[serde(default)]
    pub description: Option<String>,
}

/// Vendor `KnowledgeAccessListResponse` wrapper: `{ items, total }`.
#[derive(Debug, Deserialize)]
struct KnowledgeListResponse {
    #[serde(default)]
    items: Vec<KnowledgeEntry>,
    #[serde(rename = "total", default)]
    _total: i64,
}

/// Vendor `JSONResponse({'data': models})` wrapper for `GET /api/v1/models`
/// (`main.py:941`).
#[derive(Debug, Deserialize)]
struct ModelsListResponse {
    #[serde(default)]
    data: Vec<OwuiModel>,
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
        let list: ModelsListResponse = resp.json()?;
        Ok(list.data)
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
        Self::list_page(transport, auth, None, None).await
    }

    /// List chat summaries with vendor `page` (1-indexed) and `limit` (≤ 60)
    /// query parameters. Omitted parameters return the server's default list.
    ///
    /// # Errors
    ///
    /// As [`ModelsResource::list`]. Also [`OwuiError::InvalidInput`] for
    /// `page == 0` or `limit` outside `1..=60`.
    pub async fn list_page(
        transport: &dyn Transport,
        auth: &AuthSource,
        page: Option<u32>,
        limit: Option<u32>,
    ) -> Result<Vec<ChatListEntry>, OwuiError> {
        if page == Some(0) {
            return Err(OwuiError::InvalidInput("page must be >= 1".into()));
        }
        if let Some(limit) = limit {
            if !(1..=60).contains(&limit) {
                return Err(OwuiError::InvalidInput(
                    "limit must be between 1 and 60".into(),
                ));
            }
        }
        let mut query = Vec::new();
        if let Some(page) = page {
            query.push(format!("page={page}"));
        }
        if let Some(limit) = limit {
            query.push(format!("limit={limit}"));
        }
        let path = if query.is_empty() {
            CHATS_PATH.to_string()
        } else {
            format!("{CHATS_PATH}?{}", query.join("&"))
        };
        let resp = transport
            .request(TransportRequest::get(path, auth.clone()))
            .await?;
        resp.json()
    }

    /// Fetch a full chat document, DAG included.
    ///
    /// `chat_id` must be a canonical UUID and is path-segment encoded.
    ///
    /// # Errors
    ///
    /// As [`ModelsResource::list`], plus [`OwuiError::InvalidInput`] for a
    /// non-UUID chat id.
    pub async fn get(
        transport: &dyn Transport,
        auth: &AuthSource,
        chat_id: &str,
    ) -> Result<ChatDoc, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}", encode_path_segment(chat_id));
        let resp = transport
            .request(TransportRequest::get(path, auth.clone()))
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
        let list: KnowledgeListResponse = resp.json()?;
        Ok(list.items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockTransport;
    use serde_json::json;

    const CHAT_UUID: &str = "11111111-2222-4333-8444-555555555555";

    #[tokio::test]
    async fn models_list_decodes_vendor_data_wrapper_and_model_fields() {
        let mock = MockTransport::new();
        mock.canned(
            crate::transport::HttpMethod::Get,
            MODELS_PATH,
            200,
            json!({
                "data": [
                    {
                        "id": "qwen4-max",
                        "name": "Qwen4 Max",
                        "object": "model",
                        "created": 1_700_000_000_i64,
                        "owned_by": "openai",
                        "info": {
                            "id": "qwen4-max",
                            "base_model_id": "gpt-4",
                            "name": "Qwen4 Max",
                            "meta": { "description": null },
                            "params": { "temperature": 0.7 }
                        }
                    },
                    {
                        "id": "qwen3.8-flash",
                        "name": "qwen3.8-flash",
                        "object": "model",
                        "created": 0,
                        "owned_by": "ollama"
                    }
                ]
            }),
        );
        let models = ModelsResource::list(&mock, &AuthSource::ApiKey("sk-x".into()))
            .await
            .unwrap();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "qwen4-max");
        assert_eq!(models[0].owned_by.as_deref(), Some("openai"));
        assert_eq!(models[0].object.as_deref(), Some("model"));
        assert_eq!(models[0].created, Some(1_700_000_000));
        assert_eq!(models[0].base_model_id(), Some("gpt-4"));
        assert_eq!(models[1].display(), "qwen3.8-flash");
        assert_eq!(models[1].owned_by.as_deref(), Some("ollama"));
        assert_eq!(models[1].base_model_id(), None);
        assert_eq!(mock.call_count(), 1);
    }

    #[tokio::test]
    async fn models_list_requires_vendor_data_wrapper() {
        let mock = MockTransport::new();
        // A bare array is not what vendor GET /api/v1/models returns.
        mock.canned(
            crate::transport::HttpMethod::Get,
            MODELS_PATH,
            200,
            json!([{ "id": "qwen4-max", "name": "Qwen4 Max" }]),
        );
        let err = ModelsResource::list(&mock, &AuthSource::ApiKey("sk-x".into()))
            .await
            .unwrap_err();
        assert!(matches!(err, OwuiError::Decode(_)), "{err:?}");
    }

    #[tokio::test]
    async fn chats_list_models_vendor_chat_title_id_response() {
        let mock = MockTransport::new();
        mock.canned(
            crate::transport::HttpMethod::Get,
            CHATS_PATH,
            200,
            json!([
                {
                    "id": CHAT_UUID,
                    "title": "A",
                    "updated_at": 1_717_000_000_i64,
                    "created_at": 1_716_000_000_i64,
                    "last_read_at": null,
                    "snippet": "hello",
                    "active": false,
                    "pending_approval": false,
                    "archived": false
                }
            ]),
        );
        let chats = ChatsResource::list(&mock, &AuthSource::Anonymous)
            .await
            .unwrap();
        assert_eq!(chats.len(), 1);
        assert_eq!(chats[0].id, CHAT_UUID);
        assert_eq!(chats[0].updated_at, 1_717_000_000);
        assert_eq!(chats[0].created_at, 1_716_000_000);
        assert_eq!(chats[0].snippet.as_deref(), Some("hello"));
        assert!(!chats[0].archived);
    }

    #[tokio::test]
    async fn chats_list_ignores_invented_updated_at_alias_and_model() {
        let mock = MockTransport::new();
        mock.canned(
            crate::transport::HttpMethod::Get,
            CHATS_PATH,
            200,
            json!([
                { "id": CHAT_UUID, "title": "B", "updatedAt": 123, "model": "qwen" }
            ]),
        );
        let chats = ChatsResource::list(&mock, &AuthSource::Anonymous)
            .await
            .unwrap();
        // Camel-case alias is not part of the vendor model and is ignored.
        assert_eq!(chats[0].updated_at, 0);
    }

    #[tokio::test]
    async fn chats_list_page_uses_vendor_query_params() {
        let mock = MockTransport::new();
        mock.canned(
            crate::transport::HttpMethod::Get,
            "/api/v1/chats/?page=2&limit=60",
            200,
            json!([]),
        );
        let chats = ChatsResource::list_page(&mock, &AuthSource::Anonymous, Some(2), Some(60))
            .await
            .unwrap();
        assert_eq!(chats.len(), 0);
        assert_eq!(
            mock.last_body().unwrap().0,
            "/api/v1/chats/?page=2&limit=60"
        );
        assert!(matches!(
            ChatsResource::list_page(&mock, &AuthSource::Anonymous, Some(0), None).await,
            Err(OwuiError::InvalidInput(_))
        ));
        assert!(matches!(
            ChatsResource::list_page(&mock, &AuthSource::Anonymous, None, Some(61)).await,
            Err(OwuiError::InvalidInput(_))
        ));
    }

    #[tokio::test]
    async fn chats_get_returns_full_dag_and_validates_uuid() {
        let mock = MockTransport::new();
        mock.canned(
            crate::transport::HttpMethod::Get,
            &format!("/api/v1/chats/{CHAT_UUID}"),
            200,
            json!({
                "id": CHAT_UUID,
                "user_id": "u-1",
                "title": "Demo",
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_001_i64,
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
                }
            }),
        );
        let doc = ChatsResource::get(&mock, &AuthSource::Anonymous, CHAT_UUID)
            .await
            .unwrap();
        let flat = crate::chats::flatten_thread(doc.history().unwrap()).unwrap();
        assert_eq!(flat.len(), 2);
        assert_eq!(flat[1].model.as_deref(), Some("deepseek-v4-pro"));
        assert_eq!(doc.updated_at, 1_717_000_001);
        assert_eq!(doc.created_at, 1_717_000_000);
        // invalid uuid never touches the transport
        let err = ChatsResource::get(&mock, &AuthSource::Anonymous, "c1")
            .await
            .unwrap_err();
        assert!(matches!(err, OwuiError::InvalidInput(_)));
        assert_eq!(mock.call_count(), 1);
    }

    #[tokio::test]
    async fn knowledge_list_decodes_vendor_items_wrapper() {
        let mock = MockTransport::new();
        mock.canned(
            crate::transport::HttpMethod::Get,
            KNOWLEDGE_PATH,
            200,
            json!({
                "items": [
                    { "id": "kb1", "user_id": "u1", "name": "Docs", "description": "d",
                      "created_at": 1, "updated_at": 2 }
                ],
                "total": 1
            }),
        );
        let kbs = KnowledgeResource::list(&mock, &AuthSource::Anonymous)
            .await
            .unwrap();
        assert_eq!(kbs.len(), 1);
        assert_eq!(kbs[0].name, "Docs");
        assert_eq!(kbs[0].description.as_deref(), Some("d"));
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
