//! Axum application factory: builds the router with all routes.
//!
//! The factory is testable via [`tower::ServiceExt::oneshot`] — call
//! [`build_router`] with mock stores and send a request to verify
//! routing, status codes, and response shapes without a running server.

use axum::response::Json;
use axum::routing::{get, post};
use axum::Router;
use serde::Serialize;
use std::sync::Arc;

use crate::store::{ApiKeyStore, ChatStore, CredentialStore, SessionStore, UserStore};

/// Aggregated store facade for handlers to reach any persistence port
/// through a single [`Arc`] field.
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
}

/// Shared application state passed to every handler via [`State`].
#[derive(Clone)]
pub struct AppState {
    /// Aggregated store set (all persistence ports).
    pub stores: Arc<StoreSet>,
    /// HS256 JWT signing secret (base64-encoded).
    pub jwt_secret: String,
}

/// Build the axum [`Router`] with all routes wired.
pub fn build_router(state: AppState) -> Router {
    use crate::auth::sessions;
    use tower_http::trace::TraceLayer;
    use tracing::Level;

    Router::new()
        .route("/health", get(health))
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
        .layer(
            TraceLayer::new_for_http().make_span_with(|request: &axum::http::Request<_>| {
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
        MockApiKeyStore, MockChatStore, MockCredentialStore, MockSessionStore, MockUserStore,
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
            }),
            jwt_secret: "test-secret-key-for-jwt-encoding-at-least-256-bits-long!!".into(),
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
