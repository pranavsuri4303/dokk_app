//! Server error type → HTTP response mapping for axum.
//!
//! Every error variant implements [`axum::response::IntoResponse`] so
//! handlers can use the `?` operator with [`ServerError`].

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

/// Unified server error.
#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    /// An entity was not found (maps to 404).
    #[error("not found: {0}")]
    NotFound(String),

    /// The request was malformed or failed validation (maps to 400).
    #[error("invalid request: {0}")]
    InvalidRequest(String),

    /// Authentication is required but no valid credential was provided
    /// (maps to 401).
    #[error("unauthorized: {0}")]
    Unauthorized(String),

    /// The credential is valid but the principal lacks permission (maps to
    /// 403).
    #[error("forbidden: {0}")]
    Forbidden(String),

    /// The request conflicts with existing state (maps to 409).
    #[error("conflict: {0}")]
    Conflict(String),

    /// A database operation failed (maps to 500; detail redacted on wire).
    #[error("database error: {0}")]
    Database(String),

    /// A downstream dependency is unavailable (maps to 502).
    #[error("downstream unavailable: {0}")]
    Downstream(String),

    /// An internal invariant was violated (maps to 500).
    #[error("internal error: {0}")]
    Internal(String),
}

/// Lightweight JSON error body for HTTP responses.
#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
}

impl IntoResponse for ServerError {
    fn into_response(self) -> Response {
        let (status, msg) = match &self {
            ServerError::NotFound(m) => (StatusCode::NOT_FOUND, m.clone()),
            ServerError::InvalidRequest(m) => (StatusCode::BAD_REQUEST, m.clone()),
            ServerError::Unauthorized(m) => (StatusCode::UNAUTHORIZED, m.clone()),
            ServerError::Forbidden(m) => (StatusCode::FORBIDDEN, m.clone()),
            ServerError::Conflict(m) => (StatusCode::CONFLICT, m.clone()),
            ServerError::Database(_) => {
                // Internal detail is not exposed on the wire.
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal error".to_string(),
                )
            }
            ServerError::Downstream(m) => (StatusCode::BAD_GATEWAY, m.clone()),
            ServerError::Internal(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal error".to_string(),
            ),
        };
        (status, Json(ErrorBody { error: msg })).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;

    /// Returns the response body as a string.
    async fn body_string(resp: Response<Body>) -> String {
        let bytes = axum::body::to_bytes(resp.into_body(), 1024).await.unwrap();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    #[tokio::test]
    async fn not_found_maps_to_404() {
        let err = ServerError::NotFound("chat abc".into());
        let resp = err.into_response();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn invalid_request_maps_to_400() {
        let err = ServerError::InvalidRequest("missing field".into());
        let resp = err.into_response();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let body = body_string(resp).await;
        assert!(body.contains("missing field"), "{body}");
    }

    #[tokio::test]
    async fn database_maps_to_500_with_redacted_detail() {
        let err = ServerError::Database("sensitive stack trace".into());
        let resp = err.into_response();
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body = body_string(resp).await;
        assert!(!body.contains("sensitive"), "detail leaked: {body}");
    }

    #[tokio::test]
    async fn downstream_maps_to_502() {
        let err = ServerError::Downstream("ollama unreachable".into());
        let resp = err.into_response();
        assert_eq!(resp.status(), StatusCode::BAD_GATEWAY);
    }

    #[tokio::test]
    async fn internal_maps_to_500_with_redacted_detail() {
        let err = ServerError::Internal("invariant broken".into());
        let resp = err.into_response();
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body = body_string(resp).await;
        assert!(!body.contains("invariant"), "detail leaked: {body}");
    }
}
