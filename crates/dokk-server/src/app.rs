//! Axum application factory: builds the router with all routes.
//!
//! Testable via [`tower::ServiceExt::oneshot`] — call [`build_router`] with
//! mock stores and send requests to verify routing, status codes, and
//! response shapes without a running server.

use axum::response::Json;
use axum::routing::{delete, get, patch, post};
use axum::Router;
use serde::Serialize;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::completions::providers::Provider;
use crate::store::{
    ApiKeyStore, ChatStore, CredentialStore, FolderStore, MessageStore, ModelStore, PinStore,
    SessionStore, UserStore,
};

/// Aggregated store facade: every persistence port behind one [`Arc`].
#[derive(Clone)]
pub struct StoreSet {
    /// User store (real or mock).
    pub users: Arc<dyn UserStore>,
    /// Credential (password hash) store.
    pub credentials: Arc<dyn CredentialStore>,
    /// PKCE session store.
    pub sessions: Arc<dyn SessionStore>,
    /// API key store.
    pub api_keys: Arc<dyn ApiKeyStore>,
    /// Chat store (real or mock).
    pub chats: Arc<dyn ChatStore>,
    /// Folder store (real or mock).
    pub folders: Arc<dyn FolderStore>,
    /// Message store (real or mock).
    pub messages: Arc<dyn MessageStore>,
    /// Model store (real or mock).
    pub models: Arc<dyn ModelStore>,
    /// Pin store (real or mock).
    pub pins: Arc<dyn PinStore>,
}

/// Shared application state passed to every handler via [`State`].
#[derive(Clone)]
pub struct AppState {
    /// Aggregated store set (all persistence ports).
    pub stores: Arc<StoreSet>,
    /// HS256 JWT signing secret.
    pub jwt_secret: String,
    /// Role assigned to new signups.
    pub default_user_role: String,
    /// Signup gate; flipped off when the first admin is bootstrapped.
    pub signup_enabled: Arc<AtomicBool>,
    /// OpenAI-compatible provider (optional).
    pub openai_provider: Option<Arc<dyn Provider>>,
    /// Ollama provider (optional).
    pub ollama_provider: Option<Arc<dyn Provider>>,
}

/// Build the axum [`Router`] with all routes wired.
#[allow(clippy::too_many_lines)]
pub fn build_router(state: AppState) -> Router {
    use crate::auth::{account, keys, sessions};
    use crate::chats::{routes as chat_routes, routes_extras};
    use crate::completions::routes as completion_routes;
    use crate::folders;
    use crate::models::routes as model_routes;
    use crate::pins;
    use tower_http::trace::TraceLayer;
    use tracing::Level;

    Router::new()
        .route("/health", get(health))
        // Account endpoints.
        .route("/api/v1/auths/signup", post(account::signup))
        .route("/api/v1/auths/signin", post(account::signin))
        .route("/api/v1/auths/me", get(account::me))
        .route("/api/v1/auths/password/change", post(account::change_password))
        // API key CRUD (auth required).
        .route("/api/v1/auths/api_keys", post(keys::create_api_key).get(keys::list_api_keys))
        .route("/api/v1/auths/api_keys/{key_id}", delete(keys::revoke_api_key))
        // PKCE session endpoints.
        .route(
            "/api/v1/auths/sessions/requests",
            post(sessions::create_session_request),
        )
        .route("/auth/sessions/{session_id}", get(sessions::approval_page))
        .route(
            "/api/v1/auths/sessions/{session_id}/authorize",
            post(sessions::authorize_session),
        )
        .route(
            "/api/v1/auths/sessions/exchange",
            post(sessions::exchange_session),
        )
        .route(
            "/api/v1/auths/sessions/refresh",
            post(sessions::refresh_session),
        )
        // Chat endpoints.
        .route("/api/v1/chats/", get(chat_routes::list_chats))
        .route("/api/v1/chats/list", get(chat_routes::list_chats))
        .route("/api/v1/chats/pinned", get(chat_routes::list_pinned))
        .route("/api/v1/chats/new", post(chat_routes::create_chat))
        .route("/api/v1/chats/{id}", get(chat_routes::get_chat).post(chat_routes::update_chat).delete(chat_routes::delete_chat))
        .route("/api/v1/chats/{id}/pinned", get(routes_extras::get_pin_status))
        .route("/api/v1/chats/{id}/pin", post(routes_extras::toggle_pin))
        .route("/api/v1/chats/{id}/children", get(routes_extras::list_children))
        .route("/api/v1/chats/{id}/folder", post(routes_extras::move_to_folder))
        .route("/api/v1/chats/{id}/params", patch(routes_extras::update_params))
        .route("/api/v1/chats/{id}/tags", patch(routes_extras::update_tag_color))
        // Model endpoints.
        .route("/api/v1/models", get(model_routes::list_available_models))
        .route("/api/v1/models/model", get(model_routes::get_model_by_id))
        .route("/api/v1/models/create", post(model_routes::create_model))
        .route("/api/v1/models/model/update", post(model_routes::update_model))
        .route("/api/v1/models/model/delete", post(model_routes::delete_model))
        .route("/api/v1/models/model/toggle", post(model_routes::toggle_model))
        // Completion endpoints.
        .route("/api/chat/completions", post(completion_routes::chat_completions))
        .route("/api/v1/chat/completions", post(completion_routes::chat_completions))
        // Model stub endpoints (R6 NotImplemented).
        .route("/api/v1/models/list", get(model_routes::stub_not_implemented))
        .route("/api/v1/models/tags", get(model_routes::stub_not_implemented))
        .route("/api/v1/models/owners", get(model_routes::stub_not_implemented))
        .route("/api/v1/models/all", get(model_routes::stub_not_implemented))
        .route("/api/v1/models/base", get(model_routes::stub_not_implemented))
        .route("/api/v1/models/base/tags", get(model_routes::stub_not_implemented))
        .route("/api/v1/models/model/access/update", post(model_routes::stub_not_implemented))
        .route("/api/v1/models/model/history", get(model_routes::stub_not_implemented))
        .route("/api/v1/models/model/history/{history_id}", get(model_routes::stub_not_implemented))
        .route("/api/v1/models/model/history/{history_id}", delete(model_routes::stub_not_implemented))
        .route("/api/v1/models/model/update/version", post(model_routes::stub_not_implemented))
        .route("/api/v1/models/model/profile/image", get(model_routes::stub_not_implemented))
        .route("/api/v1/models/export", get(model_routes::stub_not_implemented))
        .route("/api/v1/models/import", post(model_routes::stub_not_implemented))
        .route("/api/v1/models/sync", post(model_routes::stub_not_implemented))
        .route("/api/models", get(model_routes::list_available_models))
        .route("/api/models/base", get(model_routes::stub_not_implemented))
        .route("/api/models/unload", post(model_routes::stub_not_implemented))
        // Folder endpoints.
        .route(
            "/api/v1/folders",
            get(folders::routes::list_folders).post(folders::routes::create_folder),
        )
        .route(
            "/api/v1/folders/active",
            get(folders::routes::list_active_folders),
        )
        .route(
            "/api/v1/folders/{id}",
            get(folders::routes::get_folder).delete(folders::routes::delete_folder),
        )
        .route(
            "/api/v1/folders/{id}/update",
            post(folders::routes::update_folder),
        )
        .route(
            "/api/v1/folders/{id}/update/parent",
            post(folders::routes::update_folder_parent),
        )
        .route(
            "/api/v1/folders/{id}/update/expanded",
            post(folders::routes::update_folder_expanded),
        )
        .route(
            "/api/v1/folders/{id}/access/update",
            post(folders::extra::update_folder_access),
        )
        .route(
            "/api/v1/folders/{id}/shared/chats",
            get(folders::extra::list_folder_chats),
        )
        .route(
            "/api/v1/folders/{id}/read",
            post(folders::extra::mark_folder_read),
        )
        .route(
            "/api/v1/folders/{id}/view",
            get(folders::extra::get_folder_view).post(folders::extra::update_folder_view),
        )
        .route(
            "/api/v1/folders/{id}/automations",
            get(folders::extra::list_folder_automations),
        )
        .route(
            "/api/v1/folders/{id}/notes",
            get(folders::extra::list_folder_notes),
        )
        .route(
            "/api/v1/folders/{id}/library",
            get(folders::extra::list_folder_library),
        )
        .route(
            "/api/v1/folders/{id}/users",
            get(folders::extra::list_folder_participants),
        )
        .route(
            "/api/v1/folders/{id}/tags",
            get(folders::extra::list_folder_tag_counts),
        )
        .route(
            "/api/v1/folders/{id}/chats/{chat_id}/status",
            patch(folders::extra::set_folder_chat_status),
        )
        .route(
            "/api/v1/folders/{id}/chats/{chat_id}/priority",
            patch(folders::extra::set_folder_chat_priority),
        )
        // Pin endpoints.
        .route(
            "/api/v1/pins",
            get(pins::routes::list_pins).post(pins::routes::create_pin),
        )
        .route(
            "/api/v1/pins/{resource_type}/{resource_id}",
            delete(pins::routes::delete_pin),
        )
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(|request: &axum::http::Request<_>| {
                    tracing::span!(
                        Level::INFO,
                        "request",
                        method = %request.method(),
                        uri = %request.uri(),
                    )
                }),
        )
        .with_state(state)
}

#[derive(Debug, Serialize)]
struct HealthResponse {
    status: String,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::{
        MockApiKeyStore, MockChatStore, MockCredentialStore, MockFolderStore, MockMessageStore,
        MockModelStore, MockPinStore, MockSessionStore, MockUserStore,
    };
    use axum::body::Body;
    use axum::http::Request;
    use axum::http::StatusCode;
    use tower::ServiceExt;

    fn test_state() -> AppState {
        AppState {
            stores: Arc::new(StoreSet {
                users: Arc::new(MockUserStore::default()),
                credentials: Arc::new(MockCredentialStore::default()),
                sessions: Arc::new(MockSessionStore::default()),
                api_keys: Arc::new(MockApiKeyStore::default()),
                chats: Arc::new(MockChatStore::default()),
                folders: Arc::new(MockFolderStore::default()),
                messages: Arc::new(MockMessageStore::default()),
                models: Arc::new(MockModelStore::default()),
                pins: Arc::new(MockPinStore::default()),
            }),
            jwt_secret: "test-secret-key-for-jwt-encoding-at-least-256-bits-long!!".into(),
            default_user_role: "pending".into(),
            signup_enabled: Arc::new(AtomicBool::new(true)),
            openai_provider: None,
            ollama_provider: None,
        }
    }

    #[tokio::test]
    async fn health_returns_200_with_json() {
        let router = build_router(test_state());
        let req = Request::builder()
            .uri("/health")
            .body(Body::empty())
            .unwrap();
        let resp = router.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(resp.into_body(), 1024).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["status"], "ok");
    }

    #[tokio::test]
    async fn unknown_route_returns_404() {
        let router = build_router(test_state());
        let req = Request::builder()
            .uri("/nonexistent")
            .body(Body::empty())
            .unwrap();
        let resp = router.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn session_requests_endpoint_rejects_get() {
        let router = build_router(test_state());
        let req = Request::builder()
            .uri("/api/v1/auths/sessions/requests")
            .method("GET")
            .body(Body::empty())
            .unwrap();
        let resp = router.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::METHOD_NOT_ALLOWED);
    }
}
