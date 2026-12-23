//! Chats domain: full vendor surface per the chats contract slice
//! (`docs/api/domains/chats.json`) and vendor `routers/chats.py`
//! at `dd63cdd5`.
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

// ---------------------------------------------------------------------------
// Wire types
// ---------------------------------------------------------------------------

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

/// Body of `POST /api/v1/chats/new` and `POST /api/v1/chats/{id}` —
/// vendor `ChatForm` (`models/chats.py:316-320`).
///
/// `chat` is required; `variables`, `folder_id`, `task_id` are optional.
/// No `extra='forbid'` — unknown top-level keys are silently ignored.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatForm {
    /// The chat payload dict (title, history, models, timestamp, etc.).
    pub chat: serde_json::Value,
    /// Optional variables dict.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variables: Option<serde_json::Value>,
    /// Optional target folder id (applied on create only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<String>,
    /// Optional task id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
}

/// One child activity row from `GET /api/v1/chats/{id}/children` —
/// vendor `ChatChildResponse` (`routers/chats.py:1523-1529`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatChild {
    pub id: String,
    pub title: String,
    /// `"subagent"`, `"process"`, or `"timer"`.
    pub r#type: String,
    /// `"waiting"`, `"running"`, `"scheduled"`, or `"done"`.
    pub status: String,
    /// Unix **seconds** (child chat row or process record).
    pub created_at: i64,
    /// Timer due time in Unix **seconds** — server converts from ns.
    #[serde(default)]
    pub due_at: Option<i64>,
}

/// Sort order for chat listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDir {
    /// Descending (default).
    Desc,
    /// Ascending.
    Asc,
}

impl SortDir {
    fn as_str(self) -> &'static str {
        match self {
            Self::Desc => "desc",
            Self::Asc => "asc",
        }
    }
}

/// Chat status filter for listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatStatus {
    /// Active (non-archived) chats only (default).
    Active,
    /// Archived chats only.
    Archived,
    /// All chats regardless of archive status.
    All,
}

impl ChatStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
            Self::All => "all",
        }
    }
}

// ---------------------------------------------------------------------------
// Resource
// ---------------------------------------------------------------------------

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

    // --- List ---

    /// List chat summaries (no history payload, no query params).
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
        self.list_with_params(page, limit, None, None, None, None, None)
            .await
    }

    /// Full-parameter chat listing.
    ///
    /// All vendor query params from `routers/chats.py:397-403`:
    /// `page`, `limit`, `include_pinned`, `include_folders`, `sort_by`,
    /// `sort_dir`, `status`.
    ///
    /// # Errors
    ///
    /// As [`ChatsResource::list_page`].
    #[allow(clippy::too_many_arguments)]
    pub async fn list_with_params(
        &self,
        page: Option<u32>,
        limit: Option<u32>,
        include_pinned: Option<bool>,
        include_folders: Option<bool>,
        sort_by: Option<&str>,
        sort_dir: Option<SortDir>,
        status: Option<ChatStatus>,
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
        if let Some(include_pinned) = include_pinned {
            if include_pinned {
                req = req.with_query("include_pinned", "true");
            }
        }
        if let Some(include_folders) = include_folders {
            if include_folders {
                req = req.with_query("include_folders", "true");
            }
        }
        if let Some(sort_by) = sort_by {
            req = req.with_query("sort_by", sort_by);
        }
        if let Some(sort_dir) = sort_dir {
            req = req.with_query("sort_dir", sort_dir.as_str());
        }
        if let Some(status) = status {
            req = req.with_query("status", status.as_str());
        }
        send_json(self.transport.as_ref(), req).await
    }

    // --- Pinned list ---

    /// The user's pinned, non-archived chats (`GET /api/v1/chats/pinned`).
    ///
    /// No query parameters. Owner's chats only. `snippet` is always null.
    /// Timestamps are Unix **seconds**.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn list_pinned(&self) -> Result<Vec<ChatListEntry>, OwuiError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/chats/pinned", self.auth.clone()),
        )
        .await
    }

    // --- Create ---

    /// Create a chat from a [`ChatForm`] (`POST /api/v1/chats/new`).
    ///
    /// The chat `id` is SERVER-GENERATED (`uuid4()` at routers/chats.py:958) —
    /// any id in the body is ignored. Dokk must adopt the returned id.
    /// Timestamps are Unix **seconds**.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn create(&self, form: &ChatForm) -> Result<ChatDoc, OwuiError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(
                "/api/v1/chats/new",
                self.auth.clone(),
                serde_json::to_value(form)?,
            ),
        )
        .await
    }

    // --- Get ---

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

    // --- Update (merge) ---

    /// Update a chat (`POST /api/v1/chats/{id}` — vendor merge-update, NOT
    /// PATCH). Body is [`ChatForm`]; the `chat` dict is merged top-level into
    /// the stored blob. History is merged per-message so stale writers never
    /// drop messages. Title lives nested at `chat.title`, never top-level.
    ///
    /// There is no `PATCH /{id}` on vendor v0.14.3 — PATCH exists only on
    /// sub-paths `/{id}/params` and `/{id}/tags`.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] (401 for unknown/non-owned chat),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn update(&self, chat_id: &str, form: &ChatForm) -> Result<ChatDoc, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), serde_json::to_value(form)?),
        )
        .await
    }

    // --- Delete ---

    /// Delete a chat (`DELETE /api/v1/chats/{id}`).
    ///
    /// Returns the bare boolean from the server (`response_model=bool` at
    /// routers/chats.py:1976). Unknown/non-owned chat returns HTTP 404.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn delete(&self, chat_id: &str) -> Result<bool, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(
                crate::transport::HttpMethod::Delete,
                path,
                self.auth.clone(),
            ),
        )
        .await
    }

    // --- Pin status / toggle ---

    /// Is this chat pinned? (`GET /api/v1/chats/{id}/pinned`).
    ///
    /// Returns the boolean pinned state, or `None` when the chat is not
    /// visible to the caller (vendor returns `bool | None`).
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn pinned_status(&self, chat_id: &str) -> Result<Option<bool>, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/pinned", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Toggle the chat pin (`POST /api/v1/chats/{id}/pin`).
    ///
    /// This is a TOGGLE — one POST both pins and unpins. Dokk reads the
    /// returned `pinned` field to learn the new state; it must not assume
    /// the flip direction. There is no separate unpin route.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] (401 when caller is not the chat owner),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn toggle_pin(&self, chat_id: &str) -> Result<ChatDoc, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/pin", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), serde_json::json!({})),
        )
        .await
    }

    // --- Children ---

    /// A chat's subagents, background processes, and scheduled timers
    /// (`GET /api/v1/chats/{id}/children`).
    ///
    /// For rendering subagent (Workspace Model) activity natively
    /// (CLAUDE.md rule 5). `due_at` is Unix **seconds**.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn children(&self, chat_id: &str) -> Result<Vec<ChatChild>, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/children", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    // --- Folder move ---

    /// Move a chat into (or out of, with `folder_id: null`) a folder
    /// (`POST /api/v1/chats/{id}/folder`).
    ///
    /// Body: `{ "folder_id": "<uuid>" | null }`. Null or absent
    /// `folder_id` moves the chat OUT of any folder.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] (401 for unauthorized move, 404 for unwritable
    /// target), [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn move_to_folder(
        &self,
        chat_id: &str,
        folder_id: Option<&str>,
    ) -> Result<ChatDoc, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/folder", encode_path_segment(chat_id));
        let body = serde_json::json!({ "folder_id": folder_id });
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }

    // --- Params ---

    /// Update a chat's generation params (`PATCH /api/v1/chats/{id}/params`).
    ///
    /// Body is a free-form JSON dict top-level MERGED into `chat.params`
    /// (vendor `models/chats.py:991-993`): new keys added, overlapping keys
    /// overwritten, keys absent from the body preserved. Owner-only.
    /// Returns the merged dict.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] (401 not-owner, 404 unknown chat),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn update_params(
        &self,
        chat_id: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/params", encode_path_segment(chat_id));
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(crate::transport::HttpMethod::Patch, path, self.auth.clone())
                .with_body(crate::transport::TransportBody::Json(params)),
        )
        .await
    }

    // --- Tags ---

    /// Update a chat tag's color (`PATCH /api/v1/chats/{id}/tags`).
    ///
    /// Body: `{ "name": "<tag-name>", "color": "<color>" }`. Only tags
    /// that already exist on the chat may be updated. Returns the new tag
    /// list for the chat (`list[TagModel]` — free-form dicts here).
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] (403 when the tag is not on the chat),
    /// [`OwuiError::Network`], [`OwuiError::Decode`],
    /// [`OwuiError::InvalidInput`] for a non-UUID id.
    pub async fn update_tags(
        &self,
        chat_id: &str,
        name: &str,
        color: &str,
    ) -> Result<Vec<serde_json::Value>, OwuiError> {
        validate_uuid(chat_id)?;
        let path = format!("/api/v1/chats/{}/tags", encode_path_segment(chat_id));
        let body = serde_json::json!({ "name": name, "color": color });
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(crate::transport::HttpMethod::Patch, path, self.auth.clone())
                .with_body(crate::transport::TransportBody::Json(body)),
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
    const FOLDER_UUID: &str = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";

    // ------------------------------------------------------------------
    // Existing tests — kept exactly as they were
    // ------------------------------------------------------------------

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

    // ------------------------------------------------------------------
    // New wire-shape tests — every endpoint
    // ------------------------------------------------------------------

    // --- list_with_params ---

    #[tokio::test]
    async fn list_with_all_params_sends_every_vendor_query_param() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/chats/?page=1&limit=10&include_pinned=true&include_folders=true&sort_by=title&sort_dir=asc&status=archived",
            200,
            json!([]),
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let chats = resource
            .list_with_params(
                Some(1),
                Some(10),
                Some(true),
                Some(true),
                Some("title"),
                Some(SortDir::Asc),
                Some(ChatStatus::Archived),
            )
            .await
            .unwrap();
        assert_eq!(chats.len(), 0);
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, HttpMethod::Get);
        assert_eq!(calls[0].path, "/api/v1/chats/");
        // Verify all query params were sent (order-insensitive match by mock)
        let query_keys: Vec<&str> = calls[0].query.iter().map(|(k, _)| k.as_str()).collect();
        assert!(query_keys.contains(&"page"));
        assert!(query_keys.contains(&"limit"));
        assert!(query_keys.contains(&"include_pinned"));
        assert!(query_keys.contains(&"include_folders"));
        assert!(query_keys.contains(&"sort_by"));
        assert!(query_keys.contains(&"sort_dir"));
        assert!(query_keys.contains(&"status"));
    }

    #[tokio::test]
    async fn list_with_false_booleans_not_sent() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/chats/?page=1&limit=5&status=all",
            200,
            json!([]),
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        // false booleans are NOT sent as query params (vendor default is false)
        let _ = resource
            .list_with_params(
                Some(1),
                Some(5),
                Some(false), // include_pinned=false → omitted
                Some(false), // include_folders=false → omitted
                None,
                None,
                Some(ChatStatus::All),
            )
            .await
            .unwrap();
        let calls = mock.calls();
        let query_keys: Vec<&str> = calls[0].query.iter().map(|(k, _)| k.as_str()).collect();
        assert!(!query_keys.contains(&"include_pinned"));
        assert!(!query_keys.contains(&"include_folders"));
    }

    // --- Pinned list ---

    #[tokio::test]
    async fn pinned_list_sends_get_with_no_query_params() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/chats/pinned",
            200,
            json!([
                {
                    "id": CHAT_UUID,
                    "title": "Pinned Chat",
                    "updated_at": 1_717_000_000_i64,
                    "created_at": 1_716_000_000_i64,
                    "last_read_at": null,
                    "snippet": null,
                    "active": false,
                    "pending_approval": false,
                    "archived": false
                }
            ]),
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let pinned = resource.list_pinned().await.unwrap();
        assert_eq!(pinned.len(), 1);
        assert_eq!(pinned[0].title, "Pinned Chat");
        assert!(pinned[0].snippet.is_none()); // always null on pinned route
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, HttpMethod::Get);
        assert_eq!(calls[0].path, "/api/v1/chats/pinned");
        assert_eq!(calls[0].query, Vec::<(String, String)>::new());
    }

    // --- Create ---

    #[tokio::test]
    async fn create_sends_post_to_new_with_chat_form() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            "/api/v1/chats/new",
            200,
            json!({
                "id": CHAT_UUID,
                "user_id": "u-1",
                "title": "New Chat",
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_001_i64,
                "chat": {
                    "title": "New Chat",
                    "timestamp": 1_717_000_000_123_i64,
                    "history": { "currentId": null, "messages": {} }
                },
                "archived": false
            }),
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let chat = resource
            .create(&ChatForm {
                chat: json!({"title": "New Chat"}),
                variables: None,
                folder_id: None,
                task_id: None,
            })
            .await
            .unwrap();
        assert_eq!(chat.id, CHAT_UUID);
        assert_eq!(chat.created_at, 1_717_000_000); // seconds
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, HttpMethod::Post);
        assert_eq!(calls[0].path, "/api/v1/chats/new");
        assert_eq!(calls[0].body_kind, crate::mock::BodyKind::Json);
        let body = calls[0].body.as_ref().unwrap();
        assert_eq!(body["chat"]["title"], "New Chat");
    }

    #[tokio::test]
    async fn create_with_folder_and_task_sends_them() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            "/api/v1/chats/new",
            200,
            json!({
                "id": CHAT_UUID,
                "title": "In Folder",
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_001_i64,
                "archived": false
            }),
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let _ = resource
            .create(&ChatForm {
                chat: json!({"title": "In Folder"}),
                variables: None,
                folder_id: Some(FOLDER_UUID.into()),
                task_id: Some("task-1".into()),
            })
            .await
            .unwrap();
        let calls = mock.calls();
        let body = calls[0].body.as_ref().unwrap();
        assert_eq!(body["folder_id"], FOLDER_UUID);
        assert_eq!(body["task_id"], "task-1");
    }

    // --- Update ---

    #[tokio::test]
    async fn update_sends_post_to_chat_id_with_chat_form() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            &format!("/api/v1/chats/{CHAT_UUID}"),
            200,
            json!({
                "id": CHAT_UUID,
                "title": "Updated",
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_100_000_i64,
                "chat": {
                    "title": "Updated",
                    "history": { "currentId": null, "messages": {} }
                },
                "archived": false
            }),
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let doc = resource
            .update(
                CHAT_UUID,
                &ChatForm {
                    chat: json!({"title": "Updated", "history": {"currentId": null, "messages": {}}}),
                    variables: None,
                    folder_id: None,
                    task_id: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(doc.title.as_deref(), Some("Updated"));
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, HttpMethod::Post);
        assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}"));
        assert_eq!(calls[0].body_kind, crate::mock::BodyKind::Json);
    }

    #[tokio::test]
    async fn update_rejects_non_uuid() {
        let mock = Arc::new(MockTransport::new());
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let err = resource
            .update(
                "bad",
                &ChatForm {
                    chat: json!({}),
                    variables: None,
                    folder_id: None,
                    task_id: None,
                },
            )
            .await
            .unwrap_err();
        assert!(matches!(err, OwuiError::InvalidInput(_)));
        assert_eq!(mock.call_count(), 0);
    }

    // --- Delete ---

    #[tokio::test]
    async fn delete_sends_delete_and_returns_bool() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(
            HttpMethod::Delete,
            &format!("/api/v1/chats/{CHAT_UUID}"),
            200,
            "true",
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let result = resource.delete(CHAT_UUID).await.unwrap();
        assert!(result);
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, HttpMethod::Delete);
        assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}"));
        assert_eq!(calls[0].body_kind, crate::mock::BodyKind::Empty);
    }

    #[tokio::test]
    async fn delete_returns_false_from_server() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(
            HttpMethod::Delete,
            &format!("/api/v1/chats/{CHAT_UUID}"),
            200,
            "false",
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let result = resource.delete(CHAT_UUID).await.unwrap();
        assert!(!result);
    }

    #[tokio::test]
    async fn delete_rejects_non_uuid() {
        let mock = Arc::new(MockTransport::new());
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let err = resource.delete("bad").await.unwrap_err();
        assert!(matches!(err, OwuiError::InvalidInput(_)));
        assert_eq!(mock.call_count(), 0);
    }

    // --- Pin status ---

    #[tokio::test]
    async fn pinned_status_sends_get_and_returns_bool() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(
            HttpMethod::Get,
            &format!("/api/v1/chats/{CHAT_UUID}/pinned"),
            200,
            "true",
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let pinned = resource.pinned_status(CHAT_UUID).await.unwrap();
        assert_eq!(pinned, Some(true));
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, HttpMethod::Get);
        assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}/pinned"));
    }

    #[tokio::test]
    async fn pinned_status_null_when_chat_not_visible() {
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(
            HttpMethod::Get,
            &format!("/api/v1/chats/{CHAT_UUID}/pinned"),
            200,
            "null",
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let pinned = resource.pinned_status(CHAT_UUID).await.unwrap();
        assert_eq!(pinned, None);
    }

    // --- Toggle pin ---

    #[tokio::test]
    async fn toggle_pin_sends_empty_body_post() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            &format!("/api/v1/chats/{CHAT_UUID}/pin"),
            200,
            json!({
                "id": CHAT_UUID,
                "title": "Pinned Chat",
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_001_i64,
                "pinned": true,
                "archived": false
            }),
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let doc = resource.toggle_pin(CHAT_UUID).await.unwrap();
        assert_eq!(doc.id, CHAT_UUID);
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, HttpMethod::Post);
        assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}/pin"));
        // Body is an empty JSON object (toggle has no payload)
        let body = calls[0].body.as_ref().unwrap();
        assert_eq!(*body, json!({}));
    }

    // --- Children ---

    #[tokio::test]
    async fn children_lists_subagents_and_timers() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/chats/{CHAT_UUID}/children"),
            200,
            json!([
                {
                    "id": "child-1",
                    "title": "Subagent A",
                    "type": "subagent",
                    "status": "running",
                    "created_at": 1_717_000_100_i64,
                    "due_at": null
                },
                {
                    "id": "child-2",
                    "title": "Timer B",
                    "type": "timer",
                    "status": "scheduled",
                    "created_at": 1_717_000_050_i64,
                    "due_at": 1_718_000_000_i64
                }
            ]),
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let children = resource.children(CHAT_UUID).await.unwrap();
        assert_eq!(children.len(), 2);
        assert_eq!(children[0].r#type, "subagent");
        assert_eq!(children[0].status, "running");
        assert_eq!(children[0].due_at, None);
        assert_eq!(children[1].r#type, "timer");
        assert_eq!(children[1].due_at, Some(1_718_000_000)); // seconds
        let calls = mock.calls();
        assert_eq!(calls[0].method, HttpMethod::Get);
        assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}/children"));
    }

    // --- Folder move ---

    #[tokio::test]
    async fn move_to_folder_sends_folder_id() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            &format!("/api/v1/chats/{CHAT_UUID}/folder"),
            200,
            json!({
                "id": CHAT_UUID,
                "title": "Moved",
                "folder_id": FOLDER_UUID,
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_001_i64,
                "archived": false
            }),
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let doc = resource
            .move_to_folder(CHAT_UUID, Some(FOLDER_UUID))
            .await
            .unwrap();
        assert_eq!(doc.id, CHAT_UUID);
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, HttpMethod::Post);
        assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}/folder"));
        let body = calls[0].body.as_ref().unwrap();
        assert_eq!(body["folder_id"], FOLDER_UUID);
    }

    #[tokio::test]
    async fn move_to_folder_null_moves_out_of_folder() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Post,
            &format!("/api/v1/chats/{CHAT_UUID}/folder"),
            200,
            json!({
                "id": CHAT_UUID,
                "title": "Unfoldered",
                "folder_id": null,
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_001_i64,
                "archived": false
            }),
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let _ = resource.move_to_folder(CHAT_UUID, None).await.unwrap();
        let calls = mock.calls();
        let body = calls[0].body.as_ref().unwrap();
        assert_eq!(body["folder_id"], serde_json::Value::Null);
    }

    // --- Params ---

    #[tokio::test]
    async fn update_params_sends_patch_with_body() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Patch,
            &format!("/api/v1/chats/{CHAT_UUID}/params"),
            200,
            json!({"temperature": 0.7, "max_tokens": 4096}),
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let new_params = resource
            .update_params(CHAT_UUID, json!({"temperature": 0.7, "max_tokens": 4096}))
            .await
            .unwrap();
        assert_eq!(new_params["temperature"], 0.7);
        assert_eq!(new_params["max_tokens"], 4096);
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, HttpMethod::Patch);
        assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}/params"));
        assert_eq!(calls[0].body_kind, crate::mock::BodyKind::Json);
    }

    // --- Tags ---

    #[tokio::test]
    async fn update_tags_sends_patch_with_name_and_color() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Patch,
            &format!("/api/v1/chats/{CHAT_UUID}/tags"),
            200,
            json!([
                {"id": "tag-1", "name": "urgent", "color": "#ff0000"}
            ]),
        );
        let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
        let tags = resource
            .update_tags(CHAT_UUID, "urgent", "#ff0000")
            .await
            .unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0]["name"], "urgent");
        assert_eq!(tags[0]["color"], "#ff0000");
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, HttpMethod::Patch);
        assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}/tags"));
        let body = calls[0].body.as_ref().unwrap();
        assert_eq!(body["name"], "urgent");
        assert_eq!(body["color"], "#ff0000");
    }
}
