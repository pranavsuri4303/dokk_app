//! Streaming completion assembly: the SSE task that runs the turn loop, persists
//! the assistant message, and emits the terminal completion. Split from `routes.rs`
//! to hold the file-length cap.

#![allow(clippy::too_many_arguments)]

use std::sync::Arc;

use chrono::Utc;
use futures::StreamExt;
use uuid::Uuid;

use crate::app::AppState;
use crate::error::ServerError;

use super::providers::{Delta, Provider, ProviderError, ProviderMessage};
use super::sse::{self, RealtimeEmit, SseStream};

/// Resolved chat context for a completion request.
#[derive(Clone)]
pub(crate) struct ChatContext {
    pub(crate) chat_id: Uuid,
    pub(crate) user_msg_id: Uuid,
    pub(crate) assistant_id: Uuid,
    pub(crate) current_parent: Option<Uuid>,
    pub(crate) title: Option<String>,
}

pub(crate) fn spawn_agentic_stream(
    state: AppState,
    auth_user_id: Uuid,
    request_id: String,
    model_id: String,
    ctx: ChatContext,
    provider: Arc<dyn Provider>,
    first_stream: futures::stream::BoxStream<'static, Result<Delta, ProviderError>>,
    tools: crate::agent::tool::ToolRegistry,
    approvals: crate::approvals::service::ApprovalService,
    events: Arc<dyn crate::store::EventLogStore>,
    messages: Vec<ProviderMessage>,
    turn_ctx: crate::agent::r#loop::TurnContext,
    emit: RealtimeEmit,
) -> SseStream {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    tokio::spawn(async move {
        let outcome = match crate::agent::r#loop::run_turn(
            provider,
            first_stream,
            &tools,
            &approvals,
            events.as_ref(),
            &model_id,
            messages,
            &turn_ctx,
            Some(&tx),
            Some(&emit),
        )
        .await
        {
            Ok(outcome) => outcome,
            Err(err) => {
                emit.emit_error(&err.to_string()).await;
                crate::agent::r#loop::TurnOutcome {
                    content: String::new(),
                    finish_reason: None,
                    pending_approval: None,
                }
            }
        };
        let content = outcome.content;
        let _ = state
            .stores
            .messages
            .update_message(
                ctx.assistant_id,
                Some(serde_json::Value::String(content.clone())),
                Some(true),
            )
            .await;
        let now = Utc::now();
        let _ = state
            .stores
            .chats
            .update_chat(
                ctx.chat_id,
                crate::store::ChatRecord {
                    id: ctx.chat_id,
                    user_id: auth_user_id,
                    title: ctx.title.clone(),
                    chat: serde_json::json!({
                        "timestamp": now.timestamp_millis(),
                        "models": [model_id],
                    }),
                    current_message_id: Some(ctx.assistant_id),
                    folder_id: None,
                    share_id: None,
                    archived_at: None,
                    meta: None,
                    created_at: now,
                    updated_at: now,
                },
            )
            .await;
        let output = sse::assistant_output(&emit.message_id, &content);
        emit.emit_done(&output, ctx.title.as_deref().unwrap_or(""), None)
            .await;
    });

    let stream = futures::stream::poll_fn(move |cx| match rx.poll_recv(cx) {
        std::task::Poll::Ready(Some(delta)) => {
            std::task::Poll::Ready(Some(Ok::<_, std::convert::Infallible>(bytes::Bytes::from(
                sse::delta_frame(&request_id, &delta),
            ))))
        }
        std::task::Poll::Ready(None) => std::task::Poll::Ready(None),
        std::task::Poll::Pending => std::task::Poll::Pending,
    })
    .chain(futures::stream::once(async {
        Ok(bytes::Bytes::from(sse::done_frame()))
    }))
    .boxed();
    SseStream::from_bytes_stream(stream)
}

pub(crate) fn loop_err_to_server(e: crate::agent::r#loop::LoopError) -> ServerError {
    match e {
        crate::agent::r#loop::LoopError::Provider(p) => crate::agent::r#loop::map_provider_err(p),
        crate::agent::r#loop::LoopError::Server(s) => s,
    }
}
