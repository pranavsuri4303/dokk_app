//! `POST /api/chat/completions` — server-side agentic completion (rule 3).
//! REST SSE is the primary surface; the turn, text deltas, and completion
//! also emit over `/ws/socket.io` via the `RealtimeHandle` port.
//! x-source: vendor/open-webui@dd63cdd5 backend/open_webui/main.py:1098-1104

use axum::extract::State;
use axum::response::IntoResponse;
use axum::Json;
use chrono::Utc;
use serde::Deserialize;
use uuid::Uuid;

use crate::acp::AcpAgent;
use crate::app::AppState;
use crate::auth::middleware::AuthUser;
use crate::error::ServerError;
use crate::store::{MessageRecord, ModelRecord};

use super::providers::{self, ProviderMessage};
use super::sse::{self, RealtimeEmit};
use super::stream::{loop_err_to_server, spawn_acp_stream, spawn_agentic_stream, ChatContext};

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
    /// Dokk-native per-turn permission mode: `supervised` | `auto-accept-edits`
    /// | `auto` | `full-access`. Defaults to `supervised`.
    #[serde(default)]
    pub permission_mode: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CompletionMessage {
    pub role: String,
    pub content: String,
}

/// # Errors
///
/// Returns `ServerError` on auth failure, missing model, provider
/// misconfiguration, chat ownership violation, or upstream failure.
#[allow(clippy::too_many_lines)]
pub async fn chat_completions(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<CompletionRequest>,
) -> Result<axum::response::Response, ServerError> {
    let model = resolve_model(&state, &body.model).await?;
    let ctx = create_or_validate_chat(&state, &auth, &body).await?;
    let turn = persist_placeholder_messages(&state, &auth, &body, &ctx).await?;

    let request_id = body.id.clone();
    let model_id = body.model.clone();
    let do_stream = body.stream;
    let emit = RealtimeEmit {
        handle: state.stores.realtime.clone(),
        user_id: auth.user_id,
        chat_id: ctx.chat_id.to_string(),
        message_id: ctx.assistant_id.to_string(),
        requester_sid: body.session_id.clone(),
    };
    emit.emit_turn(turn).await;

    let user_query = body
        .messages
        .last()
        .map(|m| m.content.clone())
        .unwrap_or_default();

    let mut tools = crate::agent::tool::ToolRegistry::default();
    crate::mcp::tools::register_user_tools(&state.stores.mcp, auth.user_id, &mut tools).await;
    let approvals = crate::approvals::service::ApprovalService::new(
        state.stores.approvals.clone(),
        state.stores.realtime.clone(),
    );
    let events = state.stores.session_events.clone();

    // ACP agent backend: session-oriented, separate from the provider loop.
    if let Some(agent) = acp_agent_for_model(&model) {
        let mode = crate::acp::PermissionMode::resolve(body.permission_mode.as_deref());
        if do_stream {
            return Ok(spawn_acp_stream(
                state,
                auth.user_id,
                request_id,
                model_id,
                ctx,
                agent,
                mode,
                approvals,
                events,
                user_query,
                emit,
            )
            .into_response());
        }
        let outcome = crate::acp::run_acp_session(
            &agent,
            &user_query,
            auth.user_id,
            ctx.chat_id,
            mode,
            None,
            None,
            &approvals,
            events.as_ref(),
        )
        .await
        .map_err(ServerError::Downstream)?;
        let resp = sse::non_streaming_response_from_content(
            request_id,
            model_id,
            &outcome.content,
            outcome.finish_reason,
        );
        let output = sse::assistant_output(&emit.message_id, &outcome.content);
        emit.emit_done(&output, ctx.title.as_deref().unwrap_or(""), None)
            .await;
        return Ok(resp.into_response());
    }

    // Direct provider path: RAG context + turn loop.
    let mut messages: Vec<ProviderMessage> = body
        .messages
        .into_iter()
        .map(|m| ProviderMessage {
            role: m.role,
            content: m.content,
            tool_calls: None,
            tool_call_id: None,
        })
        .collect();
    if let Some(context) = crate::agent::rag::build_context(&state, &model_id, &user_query).await? {
        messages.insert(
            0,
            ProviderMessage {
                role: "system".to_string(),
                content: context,
                tool_calls: None,
                tool_call_id: None,
            },
        );
    }

    let provider = providers::resolve_provider(
        model.base_model_id.as_deref(),
        state.openai_provider.as_ref(),
        state.ollama_provider.as_ref(),
    )
    .ok_or_else(|| ServerError::Downstream("no provider configured for this model".into()))?;

    let turn_ctx = crate::agent::r#loop::TurnContext {
        user_id: auth.user_id,
        session_id: ctx.chat_id,
        assistant_id: ctx.assistant_id,
        requester_sid: body.session_id.clone(),
    };

    // Pre-flight the first stream so an initial provider failure returns 502
    // before the SSE response begins.
    let first_stream = provider
        .stream(crate::agent::r#loop::build_request(
            &model_id, &messages, &tools,
        ))
        .await
        .map_err(crate::agent::r#loop::map_provider_err)?;

    if do_stream {
        Ok(spawn_agentic_stream(
            state,
            auth.user_id,
            request_id,
            model_id,
            ctx,
            provider,
            first_stream,
            tools,
            approvals,
            events,
            messages,
            turn_ctx,
            emit,
        )
        .into_response())
    } else {
        let outcome = crate::agent::r#loop::run_turn(
            provider,
            first_stream,
            &tools,
            &approvals,
            events.as_ref(),
            &model_id,
            messages,
            &turn_ctx,
            None,
            None,
        )
        .await
        .map_err(loop_err_to_server)?;
        let resp = sse::non_streaming_response_from_content(
            request_id,
            model_id,
            &outcome.content,
            outcome.finish_reason,
        );
        let output = sse::assistant_output(&emit.message_id, &outcome.content);
        emit.emit_done(&output, ctx.title.as_deref().unwrap_or(""), None)
            .await;
        Ok(resp.into_response())
    }
}

async fn resolve_model(state: &AppState, model_id: &str) -> Result<ModelRecord, ServerError> {
    state
        .stores
        .models
        .get_model(model_id)
        .await?
        .ok_or_else(|| ServerError::NotFound("model not found".into()))
}

/// Parse an ACP agent config from a model whose `base_model_id` starts with
/// `acp:` (a local ACP command carried in `meta.acp`).
fn acp_agent_for_model(model: &ModelRecord) -> Option<AcpAgent> {
    let base = model.base_model_id.as_deref()?;
    if !base.starts_with("acp:") {
        return None;
    }
    let acp = model.meta.as_ref()?.get("acp")?;
    let command = acp.get("command")?.as_str()?.to_string();
    let args = acp
        .get("args")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let display_name = acp
        .get("display_name")
        .and_then(|v| v.as_str())
        .unwrap_or("ACP agent")
        .to_string();
    let cwd = acp.get("cwd").and_then(|v| v.as_str()).map(String::from);
    Some(AcpAgent {
        command,
        args,
        display_name,
        cwd,
    })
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
            title: None,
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
            title: chat.title,
        })
    }
}

/// Insert the user + assistant placeholders; returns the `chat:messages` turn
/// payload for the newly inserted nodes (`main.py:1599-1604`).
async fn persist_placeholder_messages(
    state: &AppState,
    auth: &AuthUser,
    body: &CompletionRequest,
    ctx: &ChatContext,
) -> Result<serde_json::Value, ServerError> {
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
            content: Some(serde_json::Value::String(user_content.clone())),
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

    Ok(sse::turn_payload(
        ctx.user_msg_id,
        ctx.current_parent,
        ctx.assistant_id,
        &user_content,
        &body.model,
        now.timestamp(),
    ))
}
