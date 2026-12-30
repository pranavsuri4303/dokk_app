//! SSE (`text/event-stream`) writer: converts provider [`Delta`]s into
//! the exact wire shape the Dokk client SSE parser expects
//! (`crates/dokk-client/src/completions/sse_parser.rs`).
//! Each frame: `data: <json>\n\n`; terminal frame: `data: [DONE]\n\n`.

use std::sync::Arc;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use futures::stream::BoxStream;
use futures::StreamExt;
use serde::Serialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::realtime::emit::{
    completion_done_event, emit_message_event, response_completion_event, MessageEventTarget,
};
use crate::realtime::envelope::{event_data, EventData, KIND_CHAT_MESSAGE_ERROR};
use crate::store::RealtimeHandle;

use super::providers::Delta;

/// Realtime broadcast context for one completion reply (`get_event_emitter`
/// `request_info`: chat, message, user, requester socket).
pub struct RealtimeEmit {
    pub handle: Arc<dyn RealtimeHandle>,
    pub user_id: Uuid,
    pub chat_id: String,
    pub message_id: String,
    pub requester_sid: Option<String>,
}

impl RealtimeEmit {
    fn target(&self) -> MessageEventTarget {
        MessageEventTarget::new(self.user_id, &self.chat_id, &self.message_id)
    }

    async fn send(&self, data: EventData) {
        let _ = emit_message_event(
            self.handle.as_ref(),
            &self.target(),
            data,
            self.requester_sid.as_deref(),
        )
        .await;
    }

    /// `chat:messages`: inserted user + assistant turn (shared room only).
    pub async fn emit_turn(&self, turn: Value) {
        self.send(event_data("chat:messages", turn)).await;
    }

    /// `response:completion` (`response.output_text.delta`) with next sequence.
    pub async fn emit_delta(&self, text: &str) {
        let inner = json!({
            "type": "response.output_text.delta",
            "item_id": self.message_id,
            "output_index": 0,
            "content_index": 0,
            "delta": text,
        });
        let data =
            response_completion_event(self.handle.as_ref(), &self.chat_id, &self.message_id, inner);
        self.send(data).await;
    }

    /// Terminal `chat:completion` (`done: true`); clears the sequence baseline.
    pub async fn emit_done(&self, output: &Value, title: &str, usage: Option<Value>) {
        let data = completion_done_event(
            self.handle.as_ref(),
            &self.chat_id,
            &self.message_id,
            output,
            title,
            usage,
        );
        self.send(data).await;
    }

    /// `chat:message:error` for a mid-stream provider failure.
    pub async fn emit_error(&self, content: &str) {
        self.send(event_data(
            KIND_CHAT_MESSAGE_ERROR,
            json!({"error": {"content": content}}),
        ))
        .await;
    }

    /// `agent:tool` tool-call lifecycle event (message-scoped, user room).
    pub async fn emit_tool(&self, call: &Value) {
        self.send(event_data("agent:tool", call.clone())).await;
    }

    /// `status` turn-status event (`running` / `needs-approval` / `idle`).
    pub async fn emit_status(&self, status: &str) {
        self.send(event_data("status", json!({ "status": status })))
            .await;
    }
}

/// OR-style assistant output item (`middleware.py:5190-5199`).
#[must_use]
pub fn assistant_output(message_id: &str, content: &str) -> Value {
    json!([{
        "type": "message",
        "id": message_id,
        "status": "completed",
        "role": "assistant",
        "content": [{"type": "output_text", "text": content}],
    }])
}

/// `chat:messages` turn payload: inserted user + assistant nodes, `currentId`
/// at the new reply (`main.py:1599-1604`; message timestamps in Unix seconds).
#[must_use]
pub fn turn_payload(
    user_msg_id: Uuid,
    parent_id: Option<Uuid>,
    assistant_id: Uuid,
    user_content: &str,
    model: &str,
    timestamp_secs: i64,
) -> Value {
    let mut messages = serde_json::Map::new();
    messages.insert(
        user_msg_id.to_string(),
        json!({
            "id": user_msg_id.to_string(),
            "parentId": parent_id.map(|p| p.to_string()),
            "childrenIds": [assistant_id.to_string()],
            "role": "user",
            "content": user_content,
            "timestamp": timestamp_secs,
            "done": true,
        }),
    );
    messages.insert(
        assistant_id.to_string(),
        json!({
            "id": assistant_id.to_string(),
            "parentId": user_msg_id.to_string(),
            "childrenIds": [],
            "role": "assistant",
            "content": "",
            "timestamp": timestamp_secs,
            "model": model,
            "done": false,
        }),
    );
    json!({"messages": messages, "currentId": assistant_id.to_string()})
}

/// A single SSE `data:` frame as a byte sequence.
pub type SseFrame = bytes::Bytes;

/// Server-sent event (SSE) response from a bytes stream.
pub struct SseStream {
    inner: BoxStream<'static, Result<SseFrame, std::convert::Infallible>>,
}

impl SseStream {
    /// Build from a bytes stream.
    #[must_use]
    pub fn from_bytes_stream(
        stream: BoxStream<'static, Result<SseFrame, std::convert::Infallible>>,
    ) -> Self {
        Self { inner: stream }
    }
}

impl IntoResponse for SseStream {
    fn into_response(self) -> Response {
        let body = axum::body::Body::from_stream(self.inner);
        Response::builder()
            .status(StatusCode::OK)
            .header(axum::http::header::CONTENT_TYPE, "text/event-stream")
            .header("Cache-Control", "no-cache")
            .header("Connection", "keep-alive")
            .body(body)
            .unwrap_or_else(|_| {
                let mut resp = Response::new(axum::body::Body::from("internal error"));
                *resp.status_mut() = StatusCode::INTERNAL_SERVER_ERROR;
                resp
            })
    }
}

/// Convert a [`Delta`] into a `data: <json>\n\n` SSE frame. `chat_id` (and
/// `title`, when set) ride along on every frame so an SSE-only client can adopt
/// a brand-new chat without a socket round-trip. Extra keys are ignored by
/// older parsers (back-compat).
#[must_use]
pub fn delta_frame(request_id: &str, chat_id: &str, title: Option<&str>, delta: &Delta) -> String {
    let mut chunk = serde_json::json!({
        "id": request_id,
        "chat_id": chat_id,
        "choices": [{
            "index": 0,
            "delta": {
                "role": delta.role,
                "content": delta.content,
            },
            "finish_reason": delta.finish_reason,
        }],
    });
    if let (Some(title), Some(object)) = (title, chunk.as_object_mut()) {
        object.insert("title".into(), serde_json::json!(title));
    }
    format!(
        "data: {}\n\n",
        serde_json::to_string(&chunk).unwrap_or_default()
    )
}

/// Terminal metadata frame preceding the `[DONE]` sentinel: carries the
/// resolved `chat_id` and `title` so an SSE-only client can adopt a new chat
/// even when the reply produced no delta frame (empty content).
#[must_use]
pub fn done_meta_frame(request_id: &str, chat_id: &str, title: Option<&str>) -> String {
    let mut chunk = serde_json::json!({
        "id": request_id,
        "chat_id": chat_id,
        "done": true,
    });
    if let (Some(title), Some(object)) = (title, chunk.as_object_mut()) {
        object.insert("title".into(), serde_json::json!(title));
    }
    format!(
        "data: {}\n\n",
        serde_json::to_string(&chunk).unwrap_or_default()
    )
}

/// The `data: [DONE]\n\n` sentinel frame.
#[must_use]
pub fn done_frame() -> &'static str {
    "data: [DONE]\n\n"
}

/// Non-streaming JSON response for `stream: false` requests.
#[derive(Debug, Serialize)]
pub struct NonStreamingResponse {
    pub id: String,
    pub object: String,
    pub created: i64,
    pub model: String,
    pub choices: Vec<NonStreamingChoice>,
}

#[derive(Debug, Serialize)]
pub struct NonStreamingChoice {
    pub index: i64,
    pub message: NonStreamingMessage,
    pub finish_reason: String,
}

#[derive(Debug, Serialize)]
pub struct NonStreamingMessage {
    pub role: String,
    pub content: String,
}

/// Collect all deltas from a stream and assemble the full content.
/// If a sender is provided, each delta is forwarded for SSE output; if an
/// emitter is provided, non-empty text deltas also emit `response:completion`.
///
/// # Errors
///
/// Returns `ProviderError` if the stream yields an error.
pub async fn collect_deltas(
    mut deltas: BoxStream<'static, Result<Delta, super::providers::ProviderError>>,
    tx: Option<&tokio::sync::mpsc::UnboundedSender<Delta>>,
    emit: Option<&RealtimeEmit>,
) -> Result<(String, Option<String>), super::providers::ProviderError> {
    let mut content = String::new();
    let mut finish_reason: Option<String> = None;
    while let Some(item) = deltas.next().await {
        match item {
            Ok(delta) => {
                let text = delta.content.clone().unwrap_or_default();
                content.push_str(&text);
                if delta.finish_reason.is_some() {
                    finish_reason.clone_from(&delta.finish_reason);
                }
                if let Some(tx) = tx {
                    let _ = tx.send(delta);
                }
                if let Some(emit) = emit {
                    if !text.is_empty() {
                        emit.emit_delta(&text).await;
                    }
                }
            }
            Err(e) => return Err(e),
        }
    }
    Ok((content, finish_reason))
}

/// Non-streaming completion for `stream: false` requests.
///
/// # Errors
///
/// Returns `ProviderError` if the stream yields an error.
pub async fn non_streaming_response(
    request_id: String,
    model: String,
    deltas: BoxStream<'static, Result<Delta, super::providers::ProviderError>>,
) -> Result<Json<NonStreamingResponse>, super::providers::ProviderError> {
    let (content, finish_reason) = collect_deltas(deltas, None, None).await?;
    Ok(Json(NonStreamingResponse {
        id: request_id,
        object: "chat.completion".into(),
        created: chrono::Utc::now().timestamp(),
        model,
        choices: vec![NonStreamingChoice {
            index: 0,
            message: NonStreamingMessage {
                role: "assistant".into(),
                content,
            },
            finish_reason: finish_reason.unwrap_or_else(|| "stop".into()),
        }],
    }))
}

/// Non-streaming JSON response from an already-assembled turn outcome.
pub fn non_streaming_response_from_content(
    request_id: String,
    model: String,
    content: &str,
    finish_reason: Option<String>,
) -> Json<NonStreamingResponse> {
    Json(NonStreamingResponse {
        id: request_id,
        object: "chat.completion".into(),
        created: chrono::Utc::now().timestamp(),
        model,
        choices: vec![NonStreamingChoice {
            index: 0,
            message: NonStreamingMessage {
                role: "assistant".into(),
                content: content.to_string(),
            },
            finish_reason: finish_reason.unwrap_or_else(|| "stop".into()),
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::super::providers::Delta;
    use super::*;

    #[test]
    fn delta_frame_has_data_prefix_and_newlines() {
        let delta = Delta::content("hi");
        let frame = delta_frame("req-1", "chat-1", None, &delta);
        assert!(frame.starts_with("data: "));
        assert!(frame.contains("hi"));
        assert!(frame.contains("\"chat_id\":\"chat-1\""));
        assert!(frame.ends_with("\n\n"));
    }

    #[test]
    fn delta_frame_nulls_absent_fields() {
        let delta = Delta {
            content: Some("test".into()),
            ..Default::default()
        };
        let frame = delta_frame("rid", "c", Some("A title"), &delta);
        assert!(frame.contains("\"role\":null"));
        assert!(frame.contains("\"finish_reason\":null"));
        assert!(frame.contains("\"title\":\"A title\""));
    }

    #[test]
    fn done_frame_is_data_done() {
        assert_eq!(done_frame(), "data: [DONE]\n\n");
    }

    #[test]
    fn done_meta_frame_carries_chat_id_and_title() {
        let frame = done_meta_frame("rid", "chat-9", Some("Hello"));
        assert!(frame.starts_with("data: "));
        assert!(frame.contains("\"chat_id\":\"chat-9\""));
        assert!(frame.contains("\"title\":\"Hello\""));
        assert!(frame.contains("\"done\":true"));
        assert!(frame.ends_with("\n\n"));
    }

    #[test]
    fn done_meta_frame_omits_null_title() {
        let frame = done_meta_frame("rid", "chat-9", None);
        assert!(!frame.contains("\"title\""));
    }
}
