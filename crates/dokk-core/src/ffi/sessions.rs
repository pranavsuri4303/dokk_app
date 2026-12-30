//! `sessions` domain FFI surface — read-only durable session event log
//! (`docs/api/domains/sessions.json`). Maps `dokk-client` wire types to flat
//! `DokkSession*` records; wire types never cross `UniFFI`.

use dokk_client::resources::{SessionEvent, SessionEventsPage};

use super::{DokkController, DokkError};

/// One durable session-log row. `payload_json` is the opaque writer-owned
/// payload serialized as JSON; `created_at` is the wire ISO 8601 UTC string.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkSessionEvent {
    /// Event row id (uuid v7).
    pub id: String,
    /// Session (chat) id this event belongs to.
    pub session_id: String,
    /// Per-session monotonic sequence; the `after_seq` cursor.
    pub seq: i64,
    /// Writer-defined event kind, e.g. `tool/call`, `approval/request`.
    pub kind: String,
    /// Opaque event payload, JSON-encoded as a string.
    pub payload_json: String,
    /// ISO 8601 UTC timestamp string when the row was appended (not an epoch).
    pub created_at: String,
}

/// One cursor page of the session event log, ascending by `seq`.
#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct DokkSessionEventsPage {
    /// Events with `seq > after_seq`, ascending.
    pub events: Vec<DokkSessionEvent>,
    /// Cursor for the next read: last returned seq, the supplied cursor on an
    /// empty page, or `None` when the session has no events yet.
    pub next_seq: Option<i64>,
}

#[uniffi::export]
impl DokkController {
    /// `GET /api/v1/sessions/{id}/events`.
    ///
    /// # Errors
    ///
    /// See [`DokkError`]: `NotConfigured`, `Auth`, `Network`, `Server`, `Decode`.
    pub async fn list_session_events(
        &self,
        session_id: String,
        after_seq: Option<i64>,
    ) -> Result<DokkSessionEventsPage, DokkError> {
        let page = self
            .dispatch(move |client| async move {
                client.sessions().list_events(&session_id, after_seq).await
            })
            .await?;
        Ok(page.into())
    }
}

impl From<SessionEventsPage> for DokkSessionEventsPage {
    fn from(value: SessionEventsPage) -> Self {
        Self {
            events: value.events.into_iter().map(Into::into).collect(),
            next_seq: value.next_seq,
        }
    }
}

impl From<SessionEvent> for DokkSessionEvent {
    fn from(value: SessionEvent) -> Self {
        Self {
            id: value.id,
            session_id: value.session_id,
            seq: value.seq,
            kind: value.kind,
            payload_json: value.payload.to_string(),
            created_at: value.created_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::test_support::{api_key_controller, SESSION_UUID};
    use dokk_client::{HttpMethod, MockTransport};
    use serde_json::json;
    use std::sync::Arc;

    fn events_json() -> serde_json::Value {
        json!({
            "events": [
                {
                    "id": "01900000-0000-7000-8000-000000000001",
                    "sessionId": SESSION_UUID,
                    "seq": 0,
                    "kind": "tool/call",
                    "payload": { "calls": [{ "name": "read_file" }] },
                    "createdAt": "2026-01-02T03:04:05Z"
                },
                {
                    "id": "01900000-0000-7000-8000-000000000002",
                    "sessionId": SESSION_UUID,
                    "seq": 1,
                    "kind": "approval/request",
                    "payload": { "approvalId": "a1", "tool": "shell" },
                    "createdAt": "2026-01-02T03:04:06Z"
                }
            ],
            "nextSeq": 1
        })
    }

    #[tokio::test]
    async fn list_session_events_maps_records_and_payload_json() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/sessions/{SESSION_UUID}/events"),
            200,
            events_json(),
        );
        let c = api_key_controller(mock);
        let page = c
            .list_session_events(SESSION_UUID.into(), None)
            .await
            .unwrap();

        assert_eq!(page.next_seq, Some(1));
        assert_eq!(page.events.len(), 2);
        let first = &page.events[0];
        assert_eq!(first.id, "01900000-0000-7000-8000-000000000001");
        assert_eq!(first.session_id, SESSION_UUID);
        assert_eq!(first.seq, 0);
        assert_eq!(first.kind, "tool/call");
        assert_eq!(first.created_at, "2026-01-02T03:04:05Z");
        let payload: serde_json::Value = serde_json::from_str(&first.payload_json).unwrap();
        assert_eq!(payload, json!({ "calls": [{ "name": "read_file" }] }));
        assert_eq!(page.events[1].seq, 1);
        assert_eq!(page.events[1].kind, "approval/request");
    }

    #[tokio::test]
    async fn list_session_events_sends_cursor_and_maps_null_next_seq() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/sessions/{SESSION_UUID}/events?after_seq=2"),
            200,
            json!({ "events": [], "nextSeq": null }),
        );
        let c = api_key_controller(mock);
        let page = c
            .list_session_events(SESSION_UUID.into(), Some(2))
            .await
            .unwrap();

        assert_eq!(page.events.len(), 0);
        assert_eq!(page.next_seq, None);
    }

    #[tokio::test]
    async fn not_found_maps_to_server() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/sessions/{SESSION_UUID}/events"),
            404,
            json!({ "error": "not-found: no such session" }),
        );
        let c = api_key_controller(mock);
        let err = c
            .list_session_events(SESSION_UUID.into(), None)
            .await
            .unwrap_err();
        assert_eq!(err, DokkError::Server { status: 404 });
    }

    #[tokio::test]
    async fn forbidden_maps_to_auth() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/sessions/{SESSION_UUID}/events"),
            403,
            json!({ "error": "forbidden" }),
        );
        let c = api_key_controller(mock);
        let err = c
            .list_session_events(SESSION_UUID.into(), None)
            .await
            .unwrap_err();
        assert_eq!(err, DokkError::Auth);
    }

    #[tokio::test]
    async fn invalid_session_id_maps_to_decode_without_request() {
        let mock = Arc::new(MockTransport::new());
        let c = api_key_controller(mock.clone());
        let err = c
            .list_session_events("not-a-uuid".into(), None)
            .await
            .unwrap_err();
        assert_eq!(err, DokkError::Decode);
        assert!(mock.calls().is_empty());
    }
}
