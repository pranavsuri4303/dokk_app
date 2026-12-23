//! `completions` domain FFI surface (rule 3). Owning lane for the streaming
//! rework: Lane 1.4 (real socket.io `sid`, event listener, cancellation).

use dokk_owui::{ChatMessage as OwuiChatMessage, CompletionRequest, OwuiError, Role};
use futures::TryStreamExt as _;

use super::{DokkController, DokkError};

#[uniffi::export]
impl DokkController {
    /// Rule-3 completion (`chat_id`, fresh request `id`, `stream: true`, and
    /// `session_id` when a socket.io `sid` is available), returning the final
    /// assembled text.
    ///
    /// The messages are built from the flattened active DAG branch
    /// (`currentId → root`, root-first) plus the new user prompt. A fresh chat
    /// (no stored document) sends the single user prompt. API-key-only
    /// controllers return [`DokkError::NotConfigured`] ("PKCE session required
    /// — run dokk login").
    ///
    /// `session_id` on the wire is the socket.io connection id (`sid`, vendor
    /// `Chat.svelte:1817`), not the PKCE auth-session id. This Swift-facing
    /// entry point cannot supply one yet, so it passes `None` and the field is
    /// omitted exactly as vendor does while the socket is disconnected; the
    /// Lane 1.1 realtime client will thread the real `sid` through
    /// [`DokkController::send_message_with_socket_sid`].
    ///
    /// # Errors
    ///
    /// See [`DokkError`].
    pub async fn send_message(
        &self,
        chat_id: String,
        model_id: String,
        content: String,
    ) -> Result<String, DokkError> {
        // Lane 1.1: replace `None` with the live socket.io `sid`. Never the
        // PKCE auth-session id and never a placeholder string.
        self.send_message_with_socket_sid(chat_id, model_id, content, None)
            .await
    }
}

impl DokkController {
    /// Rule-3 completion with an explicit socket.io connection id (`sid`).
    ///
    /// Rust-side seam (not `UniFFI`-exported; the Swift surface is
    /// [`DokkController::send_message`]) so callers that own a realtime
    /// connection — Lane 1.1, the CLI, tests — can supply the `sid` the server
    /// uses for `SESSION_POOL.get(sid)` callbacks. `None` omits `session_id`
    /// on the wire (vendor-faithful while disconnected).
    ///
    /// # Errors
    ///
    /// See [`DokkError`].
    pub async fn send_message_with_socket_sid(
        &self,
        chat_id: String,
        model_id: String,
        content: String,
        socket_sid: Option<String>,
    ) -> Result<String, DokkError> {
        let request_id = uuid::Uuid::new_v4().to_string();
        self.dispatch(move |client| async move {
            // Rule 2 gate *before* any transport call (including the DAG
            // fetch): completions need a PKCE session credential. The
            // credential authorizes the request; it does not supply the wire
            // `session_id` (that is the socket.io `sid` passed in above).
            client.auth().session_id()?;
            let mut messages: Vec<OwuiChatMessage> = Vec::new();
            match client.chat_thread(&chat_id).await {
                Ok(thread) => {
                    for message in thread {
                        if let Some(role) = role_from_wire(&message.role) {
                            messages.push(OwuiChatMessage::new(role, message.content));
                        }
                    }
                }
                // Fresh chat: vendor returns 401 "Chat not found" (or 404 on
                // proxies) for a chat id that has not been persisted yet. A
                // non-canonical id is similarly treated as a brand-new chat.
                Err(OwuiError::Http { status, .. }) if status == 401 || status == 404 => {}
                Err(OwuiError::InvalidInput(_)) => {}
                Err(err) => return Err(err),
            }
            messages.push(OwuiChatMessage::new(Role::User, content));
            let req =
                CompletionRequest::agentic(model_id, messages, chat_id, request_id, socket_sid);
            let mut stream = client.stream_completion(req);
            let mut text = String::new();
            while let Some(chunk) = stream.try_next().await? {
                text.push_str(&chunk.delta_text());
            }
            Ok(text)
        })
        .await
    }
}

fn role_from_wire(role: &str) -> Option<Role> {
    match role {
        "user" => Some(Role::User),
        "assistant" => Some(Role::Assistant),
        "system" => Some(Role::System),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ffi::test_support::{session_controller, CHAT_UUID, SESSION_UUID};
    use dokk_owui::{AuthSource, HttpMethod, MockTransport};
    use serde_json::json;
    use std::sync::Arc;

    #[tokio::test]
    async fn send_message_builds_dag_context_and_omits_sid_until_lane_1_1() {
        let mock = Arc::new(MockTransport::new());
        mock.canned(
            HttpMethod::Get,
            &format!("/api/v1/chats/{CHAT_UUID}"),
            200,
            json!({
                "id": CHAT_UUID,
                "chat": { "history": {
                    "currentId": "r",
                    "messages": {
                        "q": { "id": "q", "parentId": null, "childrenIds": ["r"],
                               "role": "user", "content": "question", "timestamp": 1 },
                        "r": { "id": "r", "parentId": "q", "childrenIds": [],
                               "role": "assistant", "content": "answer", "timestamp": 2 }
                    }
                } }
            }),
        );
        mock.canned_raw(
            HttpMethod::Post,
            "/api/chat/completions",
            200,
            "data: {\"choices\":[{\"delta\":{\"content\":\"Str\"}}]}\n\n\
             data: {\"choices\":[{\"delta\":{\"content\":\"eamed!\"}}]}\n\n\
             data: [DONE]\n\n",
        );
        let c = session_controller(mock.clone(), SESSION_UUID);
        let text = c
            .send_message(CHAT_UUID.into(), "qwen3.8-flash".into(), "follow up".into())
            .await
            .unwrap();
        assert_eq!(text, "Streamed!");
        // the request body carried the rule-3 fields + DAG messages + new prompt
        let (_, body) = mock.last_body().unwrap();
        let body = body.expect("POST body");
        assert_eq!(body["chat_id"], CHAT_UUID);
        assert_eq!(body["stream"], true);
        // No socket.io sid exists before Lane 1.1: the field is omitted, and
        // the PKCE auth-session id must NOT be sent in its place.
        assert!(body.get("session_id").is_none(), "{body}");
        assert!(!body.to_string().contains(SESSION_UUID));
        assert!(body["id"].as_str().unwrap().len() >= 36, "uuid v4");
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[0]["role"], "user");
        assert_eq!(messages[0]["content"], "question");
        assert_eq!(messages[1]["role"], "assistant");
        assert_eq!(messages[1]["content"], "answer");
        assert_eq!(messages[2]["role"], "user");
        assert_eq!(messages[2]["content"], "follow up");
    }

    #[tokio::test]
    async fn send_message_fresh_chat_sends_single_message() {
        let mock = Arc::new(MockTransport::new());
        // No GET /api/v1/chats route: mock returns 404 → treated as a fresh chat.
        mock.canned_raw(
            HttpMethod::Post,
            "/api/chat/completions",
            200,
            "data: {\"choices\":[{\"delta\":{\"content\":\"hi\"}}]}\n\n\
             data: [DONE]\n\n",
        );
        let c = session_controller(mock.clone(), SESSION_UUID);
        let text = c
            .send_message(CHAT_UUID.into(), "qwen3.8-flash".into(), "hello".into())
            .await
            .unwrap();
        assert_eq!(text, "hi");
        let (_, body) = mock.last_body().unwrap();
        let body = body.unwrap();
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["role"], "user");
        assert_eq!(messages[0]["content"], "hello");
    }

    #[tokio::test]
    async fn send_message_with_socket_sid_passes_caller_sid_verbatim() {
        // Synthetic socket.io sid — not a UUID, so any swap with the PKCE
        // auth-session id would be caught.
        const SOCKET_SID: &str = "sid-xK9pQ2mN7vR4tL8w";
        let mock = Arc::new(MockTransport::new());
        mock.canned_raw(
            HttpMethod::Post,
            "/api/chat/completions",
            200,
            "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\ndata: [DONE]\n\n",
        );
        let c = session_controller(mock.clone(), SESSION_UUID);
        let text = c
            .send_message_with_socket_sid(
                CHAT_UUID.into(),
                "m".into(),
                "hello".into(),
                Some(SOCKET_SID.into()),
            )
            .await
            .unwrap();
        assert_eq!(text, "ok");
        let (_, body) = mock.last_body().unwrap();
        let body = body.expect("POST body");
        assert_eq!(body["session_id"], SOCKET_SID);
        assert_ne!(body["session_id"], SESSION_UUID);
        assert_eq!(body["chat_id"], CHAT_UUID);
        assert_eq!(body["stream"], true);
    }

    #[tokio::test]
    async fn api_key_only_send_message_is_not_configured_without_transport() {
        let mock = Arc::new(MockTransport::new());
        let c = DokkController::with_transport(
            "https://rocket.test",
            mock.clone(),
            AuthSource::ApiKey("sk-t".into()),
        );
        let err = c
            .send_message(CHAT_UUID.into(), "m".into(), "hi".into())
            .await
            .unwrap_err();
        assert_eq!(err, DokkError::NotConfigured);
        assert_eq!(mock.call_count(), 0);
    }
}
