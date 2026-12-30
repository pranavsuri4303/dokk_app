//! `chats` domain FFI surface. Owning lane for extensions: Lane 1.2
//! (pagination, merge update, delete, params/tags, pinned list).

use super::{DokkChat, DokkController, DokkError, DokkMessage};

#[uniffi::export]
impl DokkController {
    /// `GET /api/v1/chats/`.
    ///
    /// # Errors
    ///
    /// See [`DokkError`].
    pub async fn list_chats(&self) -> Result<Vec<DokkChat>, DokkError> {
        let chats = self
            .dispatch(|client| async move { client.list_chats().await })
            .await?;
        Ok(chats.iter().map(map_chat).collect())
    }

    /// `GET /api/v1/chats/{id}` followed by rule-1 flattening. The DAG never
    /// crosses the FFI — only this root-first `Vec`.
    ///
    /// # Errors
    ///
    /// See [`DokkError`]; a corrupt DAG maps to `Decode`.
    pub async fn chat_messages(&self, chat_id: String) -> Result<Vec<DokkMessage>, DokkError> {
        let msgs = self
            .dispatch(move |client| async move { client.chat_thread(&chat_id).await })
            .await?;
        Ok(msgs.iter().map(map_message).collect())
    }
}

fn map_chat(c: &dokk_client::ChatListEntry) -> DokkChat {
    DokkChat {
        id: c.id.clone(),
        title: if c.title.is_empty() {
            "Untitled".to_string()
        } else {
            c.title.clone()
        },
        // Vendor list updated_at is Unix seconds (int(time.time()));
        // convert explicitly to the FFI millisecond field.
        updated_at_unix_ms: c.updated_at.saturating_mul(1000),
    }
}

fn map_message(m: &dokk_client::RawMessage) -> DokkMessage {
    DokkMessage {
        id: m.id.clone(),
        role: m.role.clone(),
        content: m.content.clone(),
        timestamp_unix_s: m.timestamp,
        model: m.model.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::test_support::{api_key_controller, CHAT_UUID};
    use dokk_client::{HttpMethod, MockTransport};
    use serde_json::json;
    use std::sync::Arc;

    #[tokio::test]
    async fn list_chats_converts_vendor_seconds_to_ms() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            "/api/v1/chats/",
            200,
            json!([
                {
                    "id": CHAT_UUID,
                    "title": "Demo",
                    "updated_at": 1_717_000_000_i64,
                    "created_at": 1_716_000_000_i64,
                    "last_read_at": null,
                    "snippet": null,
                    "active": false,
                    "pending_approval": false,
                    "archived": false
                }
            ]),
        );
        let c = api_key_controller(mock);
        let chats = c.list_chats().await.unwrap();
        assert_eq!(
            chats,
            vec![DokkChat {
                id: CHAT_UUID.into(),
                title: "Demo".into(),
                updated_at_unix_ms: 1_717_000_000_000,
            }]
        );
    }

    #[tokio::test]
    async fn chat_messages_flattens_dag_before_ffi() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/chats/{CHAT_UUID}"),
            200,
            json!({
                "id": CHAT_UUID,
                "created_at": 1_717_000_000_i64,
                "updated_at": 1_717_000_000_i64,
                "chat": { "history": {
                    "currentId": "b",
                    "messages": {
                        "a": { "id": "a", "parentId": null, "childrenIds": ["b"],
                               "role": "user", "content": "q", "timestamp": 1_700_000_000 },
                        "b": { "id": "b", "parentId": "a", "childrenIds": [],
                               "role": "assistant", "content": "r",
                               "timestamp": 1_700_000_001, "model": "deepseek-v4-pro" }
                    }
                } }
            }),
        );
        let c = api_key_controller(mock);
        let msgs = c.chat_messages(CHAT_UUID.into()).await.unwrap();
        assert_eq!(
            msgs,
            vec![
                DokkMessage {
                    id: "a".into(),
                    role: "user".into(),
                    content: "q".into(),
                    timestamp_unix_s: 1_700_000_000,
                    model: None,
                },
                DokkMessage {
                    id: "b".into(),
                    role: "assistant".into(),
                    content: "r".into(),
                    timestamp_unix_s: 1_700_000_001,
                    model: Some("deepseek-v4-pro".into()),
                },
            ]
        );
    }
}
