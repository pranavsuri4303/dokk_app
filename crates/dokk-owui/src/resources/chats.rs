//! Chats domain: `GET /api/v1/chats/` and `GET /api/v1/chats/{id}`.
//!
//! Rule 1: the full chat document carries the UUID-keyed history DAG;
//! flattening lives in [`crate::chats`] and happens before anything crosses
//! `UniFFI`.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::chats::ChatDoc;
use crate::error::OwuiError;
use crate::resources::send_json;
use crate::transport::{encode_path_segment, validate_uuid, Transport, TransportRequest};

/// Path to the chat list (vendor `routers/chats.py` `GET /` under
/// `/api/v1/chats`).
pub const CHATS_PATH: &str = "/api/v1/chats/";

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

/// Client for the chats domain, bound to a transport + credential by
/// [`crate::OwuiClient::chats`].
#[derive(Clone)]
pub struct ChatsResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl ChatsResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// List chat summaries (no history payload).
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn list(&self) -> Result<Vec<ChatListEntry>, OwuiError> {
        self.list_page(None, None).await
    }

    /// List chat summaries with vendor `page` (1-indexed) and `limit` (≤ 60)
    /// query parameters. Omitted parameters return the server's default list.
    ///
    /// # Errors
    ///
    /// As [`ChatsResource::list`]. Also [`OwuiError::InvalidInput`] for
    /// `page == 0` or `limit` outside `1..=60`.
    pub async fn list_page(
        &self,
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
        let mut req = TransportRequest::get(CHATS_PATH, self.auth.clone());
        if let Some(page) = page {
            req = req.with_query("page", page.to_string());
        }
        if let Some(limit) = limit {
            req = req.with_query("limit", limit.to_string());
        }
        send_json(self.transport.as_ref(), req).await
    }

    /// Fetch a full chat document, DAG included.
    ///
    /// `chat_id` must be a canonical UUID (a chats-domain rule — other
    /// domains may carry non-UUID ids) and is path-segment encoded.
    ///
    /// # Errors
    ///
    /// As [`ChatsResource::list`], plus [`OwuiError::InvalidInput`] for a
    /// non-UUID chat id.
    pub async fn get(&self, chat_id: &str) -> Result<ChatDoc, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockTransport;
    use crate::transport::HttpMethod;
    use serde_json::json;

    const CHAT_UUID: &str = "11111111-2222-4333-8444-555555555555";

    #[tokio::test]
    async fn chats_list_models_vendor_chat_title_id_response() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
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
        let chats = ChatsResource::new(mock, AuthSource::Anonymous)
            .list()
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
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            CHATS_PATH,
            200,
            json!([
                { "id": CHAT_UUID, "title": "B", "updatedAt": 123, "model": "qwen" }
            ]),
        );
        let chats = ChatsResource::new(mock, AuthSource::Anonymous)
            .list()
            .await
            .unwrap();
        // Camel-case alias is not part of the vendor model and is ignored.
        assert_eq!(chats[0].updated_at, 0);
    }

    #[tokio::test]
    async fn chats_list_page_uses_vendor_query_params() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/chats/?page=2&limit=60",
            200,
            json!([]),
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let chats = resource.list_page(Some(2), Some(60)).await.unwrap();
        assert_eq!(chats.len(), 0);
        assert_eq!(
            mock.last_body().unwrap().0,
            "/api/v1/chats/?page=2&limit=60"
        );
        assert!(matches!(
            resource.list_page(Some(0), None).await,
            Err(OwuiError::InvalidInput(_))
        ));
        assert!(matches!(
            resource.list_page(None, Some(61)).await,
            Err(OwuiError::InvalidInput(_))
        ));
    }

    #[tokio::test]
    async fn chats_get_returns_full_dag_and_validates_uuid() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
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
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let doc = resource.get(CHAT_UUID).await.unwrap();
        let flat = crate::chats::flatten_thread(doc.history().unwrap()).unwrap();
        assert_eq!(flat.len(), 2);
        assert_eq!(flat[1].model.as_deref(), Some("deepseek-v4-pro"));
        assert_eq!(doc.updated_at, 1_717_000_001);
        assert_eq!(doc.created_at, 1_717_000_000);
        // invalid uuid never touches the transport
        let err = resource.get("c1").await.unwrap_err();
        assert!(matches!(err, OwuiError::InvalidInput(_)));
        assert_eq!(mock.call_count(), 1);
    }
}
