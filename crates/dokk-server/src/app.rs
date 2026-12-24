//! Axum application factory: builds the router with all routes.
//!
//! The factory is testable via [`tower::ServiceExt::oneshot`] — call
//! [`build_router`] with mock stores and send a request to verify
//! routing, status codes, and response shapes without a running server.

use axum::response::Json;
use axum::routing::get;
use axum::Router;
use serde::Serialize;

use crate::store::{ChatStore, UserStore};

/// Shared application state passed to every handler via [`State`].
#[derive(Clone)]
pub struct AppState {
    /// User store (real or mock).
    pub user_store: std::sync::Arc<dyn UserStore>,
    /// Chat store (real or mock).
    pub chat_store: std::sync::Arc<dyn ChatStore>,
}

/// Build the axum [`Router`] with all routes wired.
///
/// Routes:
/// - `GET /health` — anonymous JSON health check.
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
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
    use crate::infra::{MockChatStore, MockUserStore};
    use axum::body::Body;
    use axum::http::Request;
    use axum::http::StatusCode;
    use tower::ServiceExt;

    fn test_state() -> AppState {
        AppState {
            user_store: std::sync::Arc::new(MockUserStore::default()),
            chat_store: std::sync::Arc::new(MockChatStore::default()),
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
}
