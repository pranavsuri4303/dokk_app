//! `connections` domain — owned-server CRUD for per-user provider connections
//! (`docs/api/domains/connections.json`). Timestamps are RFC3339 strings.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::resources::send_json;
use crate::transport::{validate_uuid, HttpMethod, Transport, TransportRequest};

/// A stored provider connection. Keys are never returned; `has_key` signals presence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ConnectionResponse {
    pub id: String,
    pub user_id: String,
    /// Connector kind: `openai` | `ollama` | `mcp`.
    pub kind: String,
    pub url: String,
    pub config: Option<serde_json::Value>,
    pub has_key: bool,
    /// RFC3339 timestamp.
    pub created_at: String,
    /// RFC3339 timestamp.
    pub updated_at: String,
}

/// Body for `POST /api/v1/connections`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct CreateConnectionRequest {
    pub kind: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<serde_json::Value>,
}

/// Body for `POST /api/v1/connections/{id}/update`. Omitted fields stay unchanged.
/// `key: Some("")` clears the stored hash; `key: None` leaves it unchanged.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct UpdateConnectionRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<serde_json::Value>,
}

/// Client for the `connections` domain.
#[derive(Clone)]
#[allow(missing_docs)]
pub struct ConnectionsResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl ConnectionsResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// List the caller's connections, oldest first (`GET /api/v1/connections`).
    /// # Errors
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn list(&self) -> Result<Vec<ConnectionResponse>, DokkClientError> {
        send_json(
            self.transport.as_ref(),
            TransportRequest::get("/api/v1/connections", self.auth.clone()),
        )
        .await
    }

    /// Create a provider connection (`POST /api/v1/connections`).
    /// # Errors
    /// [`DokkClientError::Http`] (400/409) / [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn create(
        &self,
        req: &CreateConnectionRequest,
    ) -> Result<ConnectionResponse, DokkClientError> {
        let body = serde_json::to_value(req).map_err(DokkClientError::from)?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post("/api/v1/connections", self.auth.clone(), body),
        )
        .await
    }

    /// Get one connection the caller owns (`GET /api/v1/connections/{id}`).
    /// # Errors
    /// [`DokkClientError::InvalidInput`] / [`DokkClientError::Http`] (404) /
    /// [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn get(&self, id: &str) -> Result<ConnectionResponse, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/connections/{id}");
        send_json(
            self.transport.as_ref(),
            TransportRequest::get(path, self.auth.clone()),
        )
        .await
    }

    /// Delete a connection the caller owns (`DELETE /api/v1/connections/{id}`).
    /// # Errors
    /// [`DokkClientError::InvalidInput`] / [`DokkClientError::Http`] (404) /
    /// [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn delete(&self, id: &str) -> Result<bool, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/connections/{id}");
        send_json(
            self.transport.as_ref(),
            TransportRequest::new(HttpMethod::Delete, path, self.auth.clone()),
        )
        .await
    }

    /// Partially update a connection (`POST /api/v1/connections/{id}/update`).
    /// # Errors
    /// [`DokkClientError::InvalidInput`] / [`DokkClientError::Http`] (400/404/409) /
    /// [`DokkClientError::Network`] / [`DokkClientError::Decode`].
    pub async fn update(
        &self,
        id: &str,
        req: &UpdateConnectionRequest,
    ) -> Result<ConnectionResponse, DokkClientError> {
        validate_uuid(id)?;
        let path = format!("/api/v1/connections/{id}/update");
        let body = serde_json::to_value(req).map_err(DokkClientError::from)?;
        send_json(
            self.transport.as_ref(),
            TransportRequest::post(path, self.auth.clone(), body),
        )
        .await
    }
}

#[cfg(test)]
mod tests;
