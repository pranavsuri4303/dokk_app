//! `sessions` domain — read-only durable session event log
//! (`docs/api/domains/sessions.json`). One cursor page over
//! `GET /api/v1/sessions/{id}/events?after_seq=`; event `kind`/`payload` are
//! writer-owned and passed through opaquely.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::resources::send_json;
use crate::transport::{encode_path_segment, validate_uuid, Transport, TransportRequest};

/// One durable session-log row. `payload` is opaque writer-owned JSON;
/// `created_at` is the wire ISO 8601 UTC timestamp string.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct SessionEvent {
    pub id: String,
    #[serde(rename = "sessionId")]
    pub session_id: String,
    pub seq: i64,
    pub kind: String,
    pub payload: serde_json::Value,
    #[serde(rename = "createdAt")]
    pub created_at: String,
}

/// One cursor page of events ascending by `seq`, plus the next cursor
/// (`nextSeq` is null only when the session has no events yet).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct SessionEventsPage {
    pub events: Vec<SessionEvent>,
    #[serde(rename = "nextSeq")]
    pub next_seq: Option<i64>,
}

/// `sessions` domain client, bound to a transport + credential by
/// [`crate::DokkClient::sessions`].
#[derive(Clone)]
pub struct SessionsResource {
    transport: Arc<dyn Transport>,
    auth: AuthSource,
}

impl SessionsResource {
    /// Bind the domain to a transport and credential.
    #[must_use]
    pub fn new(transport: Arc<dyn Transport>, auth: AuthSource) -> Self {
        Self { transport, auth }
    }

    /// Read the session event log after a cursor
    /// (`GET /api/v1/sessions/{id}/events`).
    ///
    /// # Errors
    ///
    /// [`DokkClientError::Http`] / [`DokkClientError::Network`] /
    /// [`DokkClientError::Decode`] / [`DokkClientError::InvalidInput`] (bad UUID).
    pub async fn list_events(
        &self,
        session_id: &str,
        after_seq: Option<i64>,
    ) -> Result<SessionEventsPage, DokkClientError> {
        validate_uuid(session_id)?;
        let url = format!(
            "/api/v1/sessions/{}/events",
            encode_path_segment(session_id)
        );
        let mut req = TransportRequest::get(url, self.auth.clone());
        if let Some(after) = after_seq {
            req = req.with_query("after_seq", after.to_string());
        }
        send_json(self.transport.as_ref(), req).await
    }
}

#[cfg(test)]
#[path = "sessions/tests.rs"]
mod tests;
