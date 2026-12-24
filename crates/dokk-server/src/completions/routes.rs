//! `POST /api/chat/completions` — server-side agentic completion (rule 3).
//! REST SSE streaming in Wave B; socket.io broadcast is Wave C.
//! x-source: vendor/open-webui@dd63cdd5 backend/open_webui/main.py:1098-1104

use axum::extract::State;
use axum::response::IntoResponse;
use axum::Json;
use chrono::Utc;
use futures::StreamExt;
use serde::Deserialize;
use std::sync::Arc;
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::store::MessageRecord;

use super::providers::{self, Delta, Provider, ProviderError, ProviderMessage, ProviderRequest};
use super::sse::{self, SseStream};

/// Body of `POST /api/chat/completions`.
#[derive(Debug, Deserialize)]
pub struct CompletionRequest {
    pub model: String,
    pub messages: Vec<CompletionMessage>,
    pub id: String,
    #[serde(default)]
    pub chat_id: Option<String>,
    /// Accepted but unused for routing; `chat_id` absence drives new-chat.
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub stream: bool,
}

#[derive(Debug, Deserialize)]
pub struct CompletionMessage {
    pub role: String,
    pub content: String,
}

/// Resolved chat context for a completion request.
#[derive(Clone, Copy)]
struct ChatContext {
    chat_id: Uuid,
    user_msg_id: Uuid,
    assistant_id: Uuid,
    current_parent: Option<Uuid>,
}

/// # Errors
///
/// Returns `ServerError` on auth failure, missing model, provider
/// misconfiguration, chat ownership violation, or upstream failure.
pub async fn chat_completions(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CompletionRequest>,
) -> Result<axum::response::Response, ServerError> {
    let provider = resolve_provider_for_model(&state, &body.model).await?;
    let ctx = create_or_validate_chat(&state, &auth, &body).await?;
    persist_placeholder_messages(&state, &auth, &body, &ctx).await?;

    let request_id = body.id.clone();
    let model_id = body.model.clone();
    let do_stream = body.stream;

    let provider_req = ProviderRequest {
        model: model_id.clone(),
        messages: body
            .messages
            .into_iter()
            .map(|m| ProviderMessage {
                role: m.role,
                content: m.content,
            })
            .collect(),
    };

    let deltas = provider
        .stream(provider_req)
        .await
        .map_err(|e| provider_error_to_server(&e))?;

    if do_stream {
        Ok(
            spawn_sse_stream(state, auth.user_id, request_id, model_id, ctx, deltas)
                .into_response(),
        )
    } else {
        let resp = sse::non_streaming_response(request_id, model_id, deltas)
            .await
            .map_err(|e| provider_error_to_server(&e))?;
        Ok(resp.into_response())
    }
}

async fn resolve_provider_for_model(
    state: &AppState,
    model_id: &str,
) -> Result<Arc<dyn Provider>, ServerError> {
    let model = state
        .stores
        .models
        .get_model(model_id)
        .await?
        .ok_or_else(|| ServerError::NotFound("model not found".into()))?;

    providers::resolve_provider(
        model.base_model_id.as_deref(),
        state.openai_provider.as_ref(),
        state.ollama_provider.as_ref(),
    )
    .ok_or_else(|| ServerError::Downstream("no provider configured for this model".into()))
}

async fn create_or_validate_chat(
    state: &AppState,
    auth: &AuthUser,
    body: &CompletionRequest,
) -> Result<ChatContext, ServerError> {
    let assistant_id = Uuid::parse_str(&body.id).unwrap_or_else(|_| Uuid::now_v7());
    let user_msg_id = Uuid::now_v7();

    if body.chat_id.is_none() {
        // New-chat path: server assigns chat_id (vendor main.py:1329-1330).
        let chat_id = Uuid::now_v7();
        let now = Utc::now();
        let chat_record = crate::store::ChatRecord {
            id: chat_id,
            user_id: auth.user_id,
            title: None,
            chat: serde_json::json!({"timestamp": now.timestamp_millis()}),
            current_message_id: Some(assistant_id),
            folder_id: None,
            share_id: None,
            archived_at: None,
            meta: None,
            created_at: now,
            updated_at: now,
        };
        state.stores.chats.create_chat(chat_record).await?;
        Ok(ChatContext {
            chat_id,
            user_msg_id,
            assistant_id,
            current_parent: None,
        })
    } else {
        let chat_id = body
            .chat_id
            .as_deref()
            .map(Uuid::parse_str)
            .transpose()
            .map_err(|_| ServerError::InvalidRequest("invalid chat_id".into()))?
            .ok_or_else(|| {
                ServerError::InvalidRequest("chat_id required for existing chats".into())
            })?;
        let chat = state
            .stores
            .chats
            .get_chat(chat_id)
            .await?
            .ok_or_else(|| ServerError::NotFound("chat not found".into()))?;
        if chat.user_id != auth.user_id {
            return Err(ServerError::Forbidden("access denied".into()));
        }
        Ok(ChatContext {
            chat_id,
            user_msg_id,
            assistant_id,
            current_parent: chat.current_message_id,
        })
    }
}

async fn persist_placeholder_messages(
    state: &AppState,
    auth: &AuthUser,
    body: &CompletionRequest,
    ctx: &ChatContext,
) -> Result<(), ServerError> {
    let user_content = body
        .messages
        .last()
        .map(|m| m.content.clone())
        .unwrap_or_default();
    let now = Utc::now();

    state
        .stores
        .messages
        .append_message(MessageRecord {
            id: ctx.user_msg_id,
            chat_id: ctx.chat_id,
            user_id: Some(auth.user_id),
            parent_id: ctx.current_parent,
            role: "user".into(),
            content: Some(serde_json::Value::String(user_content)),
            output: None,
            model_id: Some(body.model.clone()),
            files: None,
            sources: None,
            meta: None,
            usage: None,
            error: None,
            status_history: None,
            done: Some(true),
            created_at: now,
            updated_at: now,
        })
        .await?;

    state
        .stores
        .messages
        .append_message(MessageRecord {
            id: ctx.assistant_id,
            chat_id: ctx.chat_id,
            user_id: Some(auth.user_id),
            parent_id: Some(ctx.user_msg_id),
            role: "assistant".into(),
            content: Some(serde_json::Value::String(String::new())),
            output: None,
            model_id: Some(body.model.clone()),
            files: None,
            sources: None,
            meta: None,
            usage: None,
            error: None,
            status_history: None,
            done: Some(false),
            created_at: now,
            updated_at: now,
        })
        .await?;
    Ok(())
}

fn spawn_sse_stream(
    state: AppState,
    auth_user_id: Uuid,
    request_id: String,
    model_id: String,
    ctx: ChatContext,
    deltas: futures::stream::BoxStream<'static, Result<Delta, ProviderError>>,
) -> SseStream {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();

    tokio::spawn(async move {
        let result = sse::collect_deltas(deltas, Some(&tx)).await;
        let (content, _finish) = result.unwrap_or_default();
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
                    title: None,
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

fn provider_error_to_server(e: &ProviderError) -> ServerError {
    match e {
        ProviderError::Http { status, body } => {
            ServerError::Downstream(format!("upstream returned {status}: {body}"))
        }
        ProviderError::InvalidResponse(m) => {
            ServerError::Downstream(format!("invalid upstream response: {m}"))
        }
        ProviderError::ModelNotFound(m) => ServerError::NotFound(m.clone()),
        ProviderError::NotConfigured(m) => {
            ServerError::Downstream(format!("provider not configured: {m}"))
        }
        ProviderError::Upstream(m) => ServerError::Downstream(m.clone()),
    }
}
