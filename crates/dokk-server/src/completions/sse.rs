//! SSE (`text/event-stream`) writer: converts provider [`Delta`]s into
//! the exact wire shape the Dokk client SSE parser expects
//! (`crates/dokk-owui/src/completions/sse_parser.rs`).
//! Each frame: `data: <json>\n\n`; terminal frame: `data: [DONE]\n\n`.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use futures::stream::BoxStream;
use futures::StreamExt;
use serde::Serialize;

use super::providers::Delta;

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

/// Convert a [`Delta`] into a `data: <json>\n\n` SSE frame.
#[must_use]
pub fn delta_frame(request_id: &str, delta: &Delta) -> String {
    let chunk = serde_json::json!({
        "id": request_id,
        "choices": [{
            "index": 0,
            "delta": {
                "role": delta.role,
                "content": delta.content,
            },
            "finish_reason": delta.finish_reason,
        }],
    });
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
/// If a sender is provided, each delta is forwarded for SSE output.
///
/// # Errors
///
/// Returns `ProviderError` if the stream yields an error.
pub async fn collect_deltas(
    mut deltas: BoxStream<'static, Result<Delta, super::providers::ProviderError>>,
    tx: Option<&tokio::sync::mpsc::UnboundedSender<Delta>>,
) -> Result<(String, Option<String>), super::providers::ProviderError> {
    let mut content = String::new();
    let mut finish_reason: Option<String> = None;
    while let Some(item) = deltas.next().await {
        match item {
            Ok(delta) => {
                if let Some(ref c) = delta.content {
                    content.push_str(c);
                }
                let has_finish = delta.finish_reason.is_some();
                if has_finish {
                    finish_reason.clone_from(&delta.finish_reason);
                }
                if let Some(tx) = tx {
                    let _ = tx.send(delta);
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
    let (content, finish_reason) = collect_deltas(deltas, None).await?;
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

#[cfg(test)]
mod tests {
    use super::super::providers::Delta;
    use super::*;

    #[test]
    fn delta_frame_has_data_prefix_and_newlines() {
        let delta = Delta::content("hi");
        let frame = delta_frame("req-1", &delta);
        assert!(frame.starts_with("data: "));
        assert!(frame.contains("hi"));
        assert!(frame.ends_with("\n\n"));
    }

    #[test]
    fn delta_frame_nulls_absent_fields() {
        let delta = Delta {
            content: Some("test".into()),
            ..Default::default()
        };
        let frame = delta_frame("rid", &delta);
        assert!(frame.contains("\"role\":null"));
        assert!(frame.contains("\"finish_reason\":null"));
    }

    #[test]
    fn done_frame_is_data_done() {
        assert_eq!(done_frame(), "data: [DONE]\n\n");
    }
}
