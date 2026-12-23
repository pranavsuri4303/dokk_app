//! Models domain: `GET /api/v1/models` (vendor `main.py` compatibility
//! route — no trailing slash) and `GET /api/v1/models/model?id=<id>`
//! (vendor `routers/models.py:866` detail route).
//!
//! Contract slice: `docs/api/domains/models.json`. Trailing-slash resolution
//! recorded there as Lane 1.3 vendor-derived (not live-verified — awaits
//! Lane 1.6).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::error::OwuiError;
use crate::resources::send_json;
use crate::transport::{Transport, TransportRequest};

/// Path to the model catalog (vendor `main.py` compatibility route
/// `GET /api/v1/models` — no trailing slash; contract
/// `x-dokk-note` Lane 1.3).
pub const MODELS_PATH: &str = "/api/v1/models";

/// Path to the model-detail query-param route (vendor `routers/models.py:866`
/// `@router.get('/model')` under prefix `/api/v1/models`, so full path is
/// `/api/v1/models/model` — no trailing slash). The id is a QUERY parameter
/// (`?id=...`), never a path segment, because ids may contain `/`.
pub const MODEL_DETAIL_PATH: &str = "/api/v1/models/model";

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

// ---------------------------------------------------------------------------
// Detail endpoint types — `GET /api/v1/models/model?id=<id>`
// Vendor `ModelAccessResponse` = `ModelUserResponse` + `write_access`
// (`models/models.py:249-250`).  Timestamps are Unix SECONDS
// (`models/models.py:220-221` comment).
// ---------------------------------------------------------------------------

/// Access grant row attached to a workspace model (vendor `AccessGrantModel`,
/// `models/access_grants.py:47-56`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwuiAccessGrant {
    /// Grant row id.
    pub id: String,
    /// Resource type (`"model"`, `"knowledge"`, …).
    pub resource_type: String,
    /// Resource id (the model id this grant applies to).
    pub resource_id: String,
    /// Principal type (`"user"`, `"group"`, `"anyone"`, …).
    pub principal_type: String,
    /// Principal id (user id, group id, or `"*"` for public).
    pub principal_id: String,
    /// Permission (`"read"` or `"write"`).
    pub permission: String,
    /// Grant creation timestamp, Unix SECONDS
    /// (`access_grants.py:33` `BigInteger` column written via
    /// `int(time.time())`).
    pub created_at: i64,
}

/// Nestable user object in model detail responses (vendor `UserResponse`,
/// `models/users.py:370-371`).
///
/// All fields except `email` are present on the response — the vendor
/// `UserResponse` extends `UserNameResponse {id, name, role}` with
/// `email`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwuiModelUser {
    /// User id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Role (`"admin"`, `"user"`, …).
    pub role: String,
    /// Email address (vendor `UserResponse`, `models/users.py:371`).
    #[serde(default)]
    pub email: Option<String>,
}

/// Full workspace model record returned by `GET /api/v1/models/model?id=<id>`
/// (vendor `ModelAccessResponse` = `ModelUserResponse` +
/// `write_access`; `models/models.py:245-250`).
///
/// `params` and `meta` are kept as `serde_json::Value` because both vendor
/// types carry `extra='allow'` (`models/models.py:118`, `:178`); the
/// contract documents `model_controls` inside `params` and a known set of
/// fields inside `meta`, but the blobs are heterogeneous and Dokk v1 is a
/// read-only client — structured access is deferred to the consuming layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwuiModelDetail {
    /// Currently-selected history version id (`models/models.py:225`).
    #[serde(default)]
    pub version_id: Option<String>,
    /// Model id — the stable selection key.
    pub id: String,
    /// Owning user's id.
    pub user_id: String,
    /// Actual upstream model for proxied requests (`models/models.py:228`).
    #[serde(default)]
    pub base_model_id: Option<String>,
    /// Human-readable display name.
    pub name: String,
    /// Inference parameters blob (vendor `ModelParams`, `extra='allow'`).
    pub params: serde_json::Value,
    /// Metadata blob (vendor `ModelMeta`, `extra='allow'`).
    pub meta: serde_json::Value,
    /// Access grant rows (`models/models.py:234`).
    #[serde(default)]
    pub access_grants: Vec<OwuiAccessGrant>,
    /// Soft-disable flag (`models/models.py:219`).
    #[serde(default)]
    pub is_active: bool,
    /// Last-update timestamp, Unix SECONDS (`models/models.py:220`).
    pub updated_at: i64,
    /// Creation timestamp, Unix SECONDS (`models/models.py:221`).
    pub created_at: i64,

    // --- ModelUserResponse fields (`models/models.py:245-246`) ---
    /// Owning user object (nullable — `UserResponse | None`).
    #[serde(default)]
    pub user: Option<OwuiModelUser>,

    // --- ModelAccessResponse fields (`models/models.py:249-250`) ---
    /// Whether the requesting user has write access to this model.
    #[serde(default)]
    pub write_access: Option<bool>,
}

// ---------------------------------------------------------------------------
// Internal envelope types (not pub)
// ---------------------------------------------------------------------------

/// Vendor `JSONResponse({'data': models})` wrapper for `GET /api/v1/models`
/// (`main.py:941`).
#[derive(Debug, Deserialize)]
struct ModelsListResponse {
    #[serde(default)]
    data: Vec<OwuiModel>,
}

// ---------------------------------------------------------------------------
// Resource
// ---------------------------------------------------------------------------

/// Client for the models domain, bound to a transport + credential by
/// [`crate::OwuiClient::models`].
#[derive(Clone)]
pub struct ModelsResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl ModelsResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// List all models the server exposes to this credential.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] / [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn list(&self) -> Result<Vec<OwuiModel>, OwuiError> {
        let list: ModelsListResponse = send_json(
            self.transport.as_ref(),
            TransportRequest::get(MODELS_PATH, self.auth.clone()),
        )
        .await?;
        Ok(list.data)
    }

    /// Fetch a single workspace model by id via `GET /api/v1/models/model?id=<id>`
    /// (vendor `routers/models.py:866-912`).
    ///
    /// The id is sent as a **query parameter** because model ids may contain
    /// `/` (vendor comment at `routers/models.py:865`). It is percent-encoded
    /// by [`TransportRequest::full_path`] through the query builder.
    ///
    /// # Errors
    ///
    /// [`OwuiError::Http`] with status 404 when the model is unknown, 401
    /// when the caller has neither read nor write access. Also
    /// [`OwuiError::Network`] / [`OwuiError::Decode`].
    pub async fn get_by_id(&self, id: &str) -> Result<OwuiModelDetail, OwuiError> {
        let req = TransportRequest::get(MODEL_DETAIL_PATH, self.auth.clone()).with_query("id", id);
        send_json(self.transport.as_ref(), req).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockTransport;
    use crate::transport::HttpMethod;
    use serde_json::json;

    // ------------------------------------------------------------------
    // list() tests (existing contract)
    // ------------------------------------------------------------------

    #[tokio::test]
    async fn models_list_decodes_vendor_data_wrapper_and_model_fields() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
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
        let models = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
            .list()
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
        let mock = Arc::new(MockTransport::new());
        // A bare array is not what vendor GET /api/v1/models returns.
        mock.canned(
            HttpMethod::Get,
            MODELS_PATH,
            200,
            json!([{ "id": "qwen4-max", "name": "Qwen4 Max" }]),
        );
        let err = ModelsResource::new(mock, AuthSource::ApiKey("sk-x".into()))
            .list()
            .await
            .unwrap_err();
        assert!(matches!(err, OwuiError::Decode(_)), "{err:?}");
    }

    #[tokio::test]
    async fn http_error_propagates_from_resource() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            MODELS_PATH,
            401,
            json!({ "detail": "Not authenticated" }),
        );
        let err = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-bad".into()))
            .list()
            .await
            .unwrap_err();
        assert!(matches!(err, OwuiError::Http { status: 401, .. }));
        assert_eq!(mock.call_count(), 1);
    }

    // ------------------------------------------------------------------
    // get_by_id() tests — wire-shape (R4)
    // ------------------------------------------------------------------

    #[tokio::test]
    async fn model_detail_wire_shape_uses_query_param_not_path_segment() {
        let mock = Arc::new(MockTransport::new());
        // Route: GET /api/v1/models/model?id=qwen4-max (query-aware match).
        mock.canned(
            HttpMethod::Get,
            "/api/v1/models/model?id=qwen4-max",
            200,
            json!({
                "version_id": "v1",
                "id": "qwen4-max",
                "user_id": "user-abc",
                "base_model_id": "gpt-4",
                "name": "Qwen4 Max",
                "params": { "temperature": 0.7 },
                "meta": { "profile_image_url": "/static/img.png", "description": "Qwen4 Max model" },
                "access_grants": [],
                "is_active": true,
                "updated_at": 1_700_000_000_i64,
                "created_at": 1_700_000_000_i64,
                "user": null,
                "write_access": false
            }),
        );
        let detail = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
            .get_by_id("qwen4-max")
            .await
            .unwrap();
        // Verify every field the contract documents.
        assert_eq!(detail.version_id.as_deref(), Some("v1"));
        assert_eq!(detail.id, "qwen4-max");
        assert_eq!(detail.user_id, "user-abc");
        assert_eq!(detail.base_model_id.as_deref(), Some("gpt-4"));
        assert_eq!(detail.name, "Qwen4 Max");
        assert_eq!(detail.params["temperature"], 0.7);
        assert_eq!(detail.meta["description"], "Qwen4 Max model");
        assert_eq!(detail.access_grants, []);
        assert!(detail.is_active);
        assert_eq!(detail.updated_at, 1_700_000_000);
        assert_eq!(detail.created_at, 1_700_000_000);
        assert_eq!(detail.user, None);
        assert_eq!(detail.write_access, Some(false));

        // Assert wire shape: method, path, query encoding.
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].method, HttpMethod::Get);
        assert_eq!(calls[0].path, "/api/v1/models/model");
        assert_eq!(
            calls[0].query,
            vec![("id".to_string(), "qwen4-max".to_string())]
        );
    }

    #[tokio::test]
    async fn model_detail_with_user_and_write_access() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/models/model?id=qwen3.8-flash",
            200,
            json!({
                "id": "qwen3.8-flash",
                "user_id": "user-xyz",
                "name": "qwen3.8-flash",
                "params": {},
                "meta": {},
                "access_grants": [
                    {
                        "id": "grant-1",
                        "resource_type": "model",
                        "resource_id": "qwen3.8-flash",
                        "principal_type": "user",
                        "principal_id": "user-xyz",
                        "permission": "write",
                        "created_at": 1_700_000_001_i64
                    }
                ],
                "is_active": true,
                "updated_at": 1_700_000_001_i64,
                "created_at": 1_700_000_000_i64,
                "user": {
                    "id": "user-xyz",
                    "name": "Test User",
                    "role": "admin",
                    "email": "test@example.com"
                },
                "write_access": true
            }),
        );
        let detail = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
            .get_by_id("qwen3.8-flash")
            .await
            .unwrap();
        assert_eq!(detail.id, "qwen3.8-flash");
        assert!(detail.version_id.is_none());
        assert_eq!(detail.user_id, "user-xyz");
        assert!(detail.base_model_id.is_none());
        assert_eq!(detail.access_grants.len(), 1);
        let grant = &detail.access_grants[0];
        assert_eq!(grant.id, "grant-1");
        assert_eq!(grant.resource_type, "model");
        assert_eq!(grant.principal_type, "user");
        assert_eq!(grant.permission, "write");
        assert_eq!(grant.created_at, 1_700_000_001);
        let user = detail.user.as_ref().unwrap();
        assert_eq!(user.id, "user-xyz");
        assert_eq!(user.name, "Test User");
        assert_eq!(user.role, "admin");
        assert_eq!(user.email.as_deref(), Some("test@example.com"));
        assert_eq!(detail.write_access, Some(true));
    }

    #[tokio::test]
    async fn model_detail_not_found_maps_to_404() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/models/model?id=unknown",
            404,
            json!({ "detail": "Not Found" }),
        );
        let err = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
            .get_by_id("unknown")
            .await
            .unwrap_err();
        assert!(
            matches!(err, OwuiError::Http { status: 404, .. }),
            "{err:?}"
        );
        assert_eq!(mock.call_count(), 1);
    }

    #[tokio::test]
    async fn model_detail_access_denied_maps_to_401() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/models/model?id=secret-model",
            401,
            json!({ "detail": "Access Prohibited" }),
        );
        let err = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
            .get_by_id("secret-model")
            .await
            .unwrap_err();
        assert!(
            matches!(err, OwuiError::Http { status: 401, .. }),
            "{err:?}"
        );
    }

    #[tokio::test]
    async fn model_detail_id_with_slash_is_query_encoded() {
        // Vendor `routers/models.py:865`: ids may contain '/' — the query
        // parameter is percent-encoded by TransportRequest::full_path.
        // The mock receives the path+query as a combined match string,
        // but the recorded call preserves the query pairs separately.
        let mock = Arc::new(MockTransport::new());
        let id_with_slash = "ext:conn/store";
        mock.canned(
            HttpMethod::Get,
            "/api/v1/models/model?id=ext%3Aconn%2Fstore",
            200,
            json!({
                "id": "ext:conn/store",
                "user_id": "user-1",
                "name": "External Model",
                "params": {},
                "meta": {},
                "is_active": true,
                "updated_at": 0_i64,
                "created_at": 0_i64
            }),
        );
        let detail = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
            .get_by_id(id_with_slash)
            .await
            .unwrap();
        assert_eq!(detail.id, id_with_slash);
        let calls = mock.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].path, "/api/v1/models/model");
        // The query is recorded decoded; the transport layer percent-encodes
        // on the wire via form_urlencoded::Serializer.
        assert_eq!(
            calls[0].query,
            vec![("id".to_string(), id_with_slash.to_string())]
        );
    }

    #[tokio::test]
    async fn model_detail_timestamps_are_unix_seconds() {
        // Vendor `models/models.py:220-221`: epoch seconds (BigInteger).
        let mock = Arc::new(MockTransport::new());
        // A real-world timestamp: 2026-11-15T12:00:00Z
        let ts: i64 = 1_779_580_800;
        mock.canned(
            HttpMethod::Get,
            "/api/v1/models/model?id=ts-test",
            200,
            json!({
                "id": "ts-test",
                "user_id": "user-1",
                "name": "Timestamp Test",
                "params": {},
                "meta": {},
                "is_active": true,
                "updated_at": ts,
                "created_at": ts
            }),
        );
        let detail = ModelsResource::new(mock.clone(), AuthSource::ApiKey("sk-x".into()))
            .get_by_id("ts-test")
            .await
            .unwrap();
        assert_eq!(detail.created_at, 1_779_580_800);
        assert_eq!(detail.updated_at, 1_779_580_800);
        // Sanity: this is a plausible Unix-seconds timestamp (not milliseconds).
        assert!(detail.created_at > 1_000_000_000);
        assert!(detail.created_at < 3_000_000_000);
    }
}
