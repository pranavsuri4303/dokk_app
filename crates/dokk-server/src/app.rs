//! Axum application factory: builds the router with all routes.
//!
//! The factory is testable via [`tower::ServiceExt::oneshot`] — call
//! [`build_router`] with mock stores and send a request to verify
//! routing, status codes, and response shapes without a running server.

use axum::response::Json;
use axum::routing::{get, post};
use axum::Router;
use serde::Serialize;

use crate::store::{ApiKeyStore, ChatStore, CredentialStore, SessionStore, UserStore};

/// Shared application state passed to every handler via [`State`].
#[derive(Clone)]
pub struct AppState {
    /// User store (real or mock).
    pub user_store: std::sync::Arc<dyn UserStore>,
    /// Chat store (real or mock).
    pub chat_store: std::sync::Arc<dyn ChatStore>,
    /// Credential (password hash) store.
    pub credential_store: std::sync::Arc<dyn CredentialStore>,
    /// PKCE session store.
    pub session_store: std::sync::Arc<dyn SessionStore>,
    /// API key store.
    pub api_key_store: std::sync::Arc<dyn ApiKeyStore>,
    /// HS256 JWT signing secret (base64-encoded).
    pub jwt_secret: String,
}

/// Build the axum [`Router`] with all routes wired.
///
/// Routes:
/// - `GET /health` — anonymous JSON health check.
/// - `POST /api/v1/auths/sessions/requests` — PKCE session request.
/// - `GET /auth/sessions/{session_id}` — browser approval page.
/// - `POST /api/v1/auths/sessions/{session_id}/authorize` — approve/deny.
/// - `POST /api/v1/auths/sessions/exchange` — code → tokens.
/// - `POST /api/v1/auths/sessions/refresh` — token rotation.
/// - API key CRUD (S3 — stubbed with [`NotImplemented`] until auth middleware lands).
pub fn build_router(state: AppState) -> Router {
    use crate::auth::sessions;
    use tower_http::trace::TraceLayer;
    use tracing::Level;

    Router::new()
        .route("/health", get(health))
        // PKCE session endpoints (contract: auths.json).
        .route(
            "/api/v1/auths/sessions/requests",
            post(sessions::create_session_request),
        )
        .route(
            "/auth/sessions/{session_id}",
            get(sessions::approval_page),
        )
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

/// `GET /health` — anonymous status endpoint.
///
/// Returns `{"status":"ok"}` with a 200, proving the server is alive
/// and the router is wired. No auth, no database access.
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
            user_store: std::sync::Arc::new(MockUserStore::default()),
            chat_store: std::sync::Arc::new(MockChatStore::default()),
            credential_store: std::sync::Arc::new(MockCredentialStore::default()),
            session_store: std::sync::Arc::new(MockSessionStore::default()),
            api_key_store: std::sync::Arc::new(MockApiKeyStore::default()),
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
