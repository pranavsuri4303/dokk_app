#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use axum::http::StatusCode;
use axum::response::Json;
use axum::routing::{get, patch, post};
use axum::Router;
use serde_json::{json, Value};

use crate::app::AppState;

/// R6 `NotImplemented` stubs for the deferred knowledge surface: in-flight upload
/// polling, export, global reindex, incremental sync, external vector stores.
async fn not_implemented() -> (StatusCode, Json<Value>) {
    (
        StatusCode::NOT_IMPLEMENTED,
        Json(json!({"error": "NotImplemented: deferred knowledge endpoint"})),
    )
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/knowledge/{id}/files/pending", get(not_implemented))
        .route("/api/v1/knowledge/{id}/files/failed", get(not_implemented))
        .route("/api/v1/knowledge/{id}/export", get(not_implemented))
        .route("/api/v1/knowledge/reindex", post(not_implemented))
        .route("/api/v1/knowledge/metadata/reindex", post(not_implemented))
        .route("/api/v1/knowledge/{id}/sync/diff", post(not_implemented))
        .route("/api/v1/knowledge/{id}/sync/cleanup", post(not_implemented))
        .route(
            "/api/v1/knowledge/external/connections",
            get(not_implemented).post(not_implemented),
        )
        .route(
            "/api/v1/knowledge/external/connections/{id}",
            get(not_implemented)
                .patch(not_implemented)
                .delete(not_implemented),
        )
        .route(
            "/api/v1/knowledge/external/connections/{id}/test",
            post(not_implemented),
        )
        .route(
            "/api/v1/knowledge/external/connections/{id}/retrieve-test",
            post(not_implemented),
        )
        .route(
            "/api/v1/knowledge/external/source/test",
            post(not_implemented),
        )
        .route(
            "/api/v1/knowledge/external/source/stores",
            post(not_implemented),
        )
        .route(
            "/api/v1/knowledge/external/knowledge/create",
            post(not_implemented),
        )
        .route(
            "/api/v1/knowledge/external/source/create",
            post(not_implemented),
        )
        .route(
            "/api/v1/knowledge/external/source/{id}",
            patch(not_implemented),
        )
}
