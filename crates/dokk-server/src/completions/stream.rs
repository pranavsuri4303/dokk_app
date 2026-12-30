//! Streaming completion assembly: the shared turn executor that runs any
//! [`BackendSelection`], persists the assistant message, and emits the terminal
//! completion. Split from `routes.rs` to hold the file-length cap.

#![allow(clippy::too_many_arguments)]

use std::sync::Arc;

use chrono::Utc;
use futures::StreamExt;
use tokio::sync::mpsc::UnboundedSender;
use uuid::Uuid;

use crate::acp::PermissionMode;
use crate::agent::backend::{AgentBackend, BackendError, BackendSelection, TurnRequest};
use crate::agent::r#loop::{map_provider_err, LoopError, TurnOutcome};
use crate::app::AppState;
use crate::error::ServerError;
use crate::store::ChatRecord;

use super::providers::Delta;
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

/// Spawn the shared turn executor as an SSE task: run the selected backend,
/// forward deltas, and finalize the assistant message on completion or error.
pub(crate) fn spawn_backend_stream(
    state: AppState,
    auth_user_id: Uuid,
    request_id: String,
    model_id: String,
    ctx: ChatContext,
    backend: BackendSelection,
    mode: PermissionMode,
    approvals: crate::approvals::service::ApprovalService,
    events: Arc<dyn crate::store::EventLogStore>,
    emit: RealtimeEmit,
) -> SseStream {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let chat_id = ctx.chat_id;
    let title = ctx.title.clone();

    tokio::spawn(async move {
        let req = TurnRequest {
            model: model_id.clone(),
            user_id: auth_user_id,
            session_id: ctx.chat_id,
            assistant_id: ctx.assistant_id,
            requester_sid: emit.requester_sid.clone(),
            permission_mode: mode,
        };
        let outcome = match run_backend(
            backend,
            &req,
            Some(&tx),
            Some(&emit),
            &approvals,
            events.as_ref(),
        )
        .await
        {
            Ok(outcome) => outcome,
            Err(err) => {
                emit.emit_error(&err.to_string()).await;
                TurnOutcome {
                    content: String::new(),
                    finish_reason: None,
                    pending_approval: None,
                }
            }
        };
        finalize_turn(
            &state,
            auth_user_id,
            &model_id,
            &ctx,
            &outcome.content,
            &emit,
        )
        .await;
    });

    sse_from_channel(request_id, chat_id, title, rx)
}

/// Run the selected backend synchronously (non-streaming), finalize the
/// assistant message, and return the assembled content + finish reason.
///
/// # Errors
/// Returns `ServerError` when the backend fails (mirrors the old 502 path).
pub(crate) async fn run_backend_non_stream(
    state: &AppState,
    auth_user_id: Uuid,
    model_id: &str,
    ctx: &ChatContext,
    backend: BackendSelection,
    mode: PermissionMode,
    approvals: &crate::approvals::service::ApprovalService,
    events: &dyn crate::store::EventLogStore,
    emit: &RealtimeEmit,
) -> Result<(String, Option<String>), ServerError> {
    let req = TurnRequest {
        model: model_id.to_string(),
        user_id: auth_user_id,
        session_id: ctx.chat_id,
        assistant_id: ctx.assistant_id,
        requester_sid: emit.requester_sid.clone(),
        permission_mode: mode,
    };
    let outcome = run_backend(backend, &req, None, None, approvals, events)
        .await
        .map_err(backend_err_to_server)?;
    let finish_reason = outcome.finish_reason.clone();
    finalize_turn(state, auth_user_id, model_id, ctx, &outcome.content, emit).await;
    Ok((outcome.content, finish_reason))
}

/// The single seam invocation shared by both streaming and non-streaming paths.
async fn run_backend(
    backend: BackendSelection,
    req: &TurnRequest,
    tx: Option<&UnboundedSender<Delta>>,
    emit: Option<&RealtimeEmit>,
    approvals: &crate::approvals::service::ApprovalService,
    events: &dyn crate::store::EventLogStore,
) -> Result<TurnOutcome, BackendError> {
    Box::new(backend)
        .execute(req, tx, emit, approvals, events)
        .await
}

async fn finalize_turn(
    state: &AppState,
    auth_user_id: Uuid,
    model_id: &str,
    ctx: &ChatContext,
    content: &str,
    emit: &RealtimeEmit,
) {
    let _ = state
        .stores
        .messages
        .update_message(
            ctx.assistant_id,
            Some(serde_json::Value::String(content.to_string())),
            Some(true),
        )
        .await;
    let now = Utc::now();
    let _ = state
        .stores
        .chats
        .update_chat(
            ctx.chat_id,
            ChatRecord {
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
    let output = sse::assistant_output(&emit.message_id, content);
    emit.emit_done(&output, ctx.title.as_deref().unwrap_or(""), None)
        .await;
}

// Owned `title`/`chat_id` are cloned into each stream segment; by-value is the
// natural API for a helper that hands them to two independent futures.
#[allow(clippy::needless_pass_by_value)]
fn sse_from_channel(
    request_id: String,
    chat_id: Uuid,
    title: Option<String>,
    mut rx: tokio::sync::mpsc::UnboundedReceiver<Delta>,
) -> SseStream {
    let chat_id = chat_id.to_string();
    let delta_title = title.clone();
    let delta_request_id = request_id.clone();
    let delta_chat_id = chat_id.clone();
    let stream = futures::stream::poll_fn(move |cx| match rx.poll_recv(cx) {
        std::task::Poll::Ready(Some(delta)) => {
            std::task::Poll::Ready(Some(Ok::<_, std::convert::Infallible>(bytes::Bytes::from(
                sse::delta_frame(
                    &delta_request_id,
                    &delta_chat_id,
                    delta_title.as_deref(),
                    &delta,
                ),
            ))))
        }
        std::task::Poll::Ready(None) => std::task::Poll::Ready(None),
        std::task::Poll::Pending => std::task::Poll::Pending,
    });

    let meta_request_id = request_id.clone();
    let meta_chat_id = chat_id.clone();
    let meta_title = title.clone();
    let meta = futures::stream::once(async move {
        Ok(bytes::Bytes::from(sse::done_meta_frame(
            &meta_request_id,
            &meta_chat_id,
            meta_title.as_deref(),
        )))
    });

    let stream = stream
        .chain(meta)
        .chain(futures::stream::once(async {
            Ok(bytes::Bytes::from(sse::done_frame()))
        }))
        .boxed();
    SseStream::from_bytes_stream(stream)
}

pub(crate) fn backend_err_to_server(e: BackendError) -> ServerError {
    match e {
        BackendError::Loop(l) => match l {
            LoopError::Provider(p) => map_provider_err(p),
            LoopError::Server(s) => s,
        },
        BackendError::Acp(s) => ServerError::Downstream(s),
    }
}
