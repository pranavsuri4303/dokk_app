//! Turn→step tool loop (Wave 1): stream, accumulate tool calls, execute via the
//! registry, feed results back, repeat up to [`MAX_STEPS`]. RAG context is
//! assembled by `agent::rag` and injected by the caller before `run_turn`.

#![allow(missing_docs, clippy::missing_errors_doc, clippy::too_many_arguments)]

use std::collections::HashMap;
use std::sync::Arc;

use futures::stream::BoxStream;
use futures::StreamExt;
use serde_json::{json, Value};
use tokio::sync::mpsc::UnboundedSender;
use uuid::Uuid;

use crate::acp::PermissionMode;
use crate::approvals::service::ApprovalService;
use crate::completions::providers::{
    Delta, Provider, ProviderError, ProviderMessage, ProviderRequest, ToolCall,
};
use crate::completions::sse::RealtimeEmit;
use crate::error::ServerError;
use crate::store::EventLogStore;

use super::capability::ApprovalPolicy;
use super::tool::{ToolContext, ToolError, ToolRegistry, ToolResult};

/// Maximum tool-loop steps per turn (bounded to avoid runaway loops).
pub const MAX_STEPS: usize = 4;

/// Identity for one agentic turn.
#[derive(Debug, Clone)]
pub struct TurnContext {
    pub user_id: Uuid,
    pub session_id: Uuid,
    pub assistant_id: Uuid,
    pub requester_sid: Option<String>,
    /// Per-turn permission mode, resolved from the wire request (ACP levels).
    pub permission_mode: PermissionMode,
}

/// Final result of an agentic turn.
#[derive(Debug)]
pub struct TurnOutcome {
    pub content: String,
    pub finish_reason: Option<String>,
    /// Set when a tool required approval and the turn paused for the client.
    pub pending_approval: Option<Uuid>,
}

/// Loop error: keeps the provider's own message for in-stream error emission,
/// distinct from server/tool failures.
#[derive(Debug)]
pub enum LoopError {
    Provider(ProviderError),
    Server(ServerError),
}

impl std::fmt::Display for LoopError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Provider(e) => write!(f, "{e}"),
            Self::Server(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LoopError {}

impl From<ProviderError> for LoopError {
    fn from(e: ProviderError) -> Self {
        Self::Provider(e)
    }
}

impl From<ServerError> for LoopError {
    fn from(e: ServerError) -> Self {
        Self::Server(e)
    }
}

enum ExecOutcome {
    Done(ToolResult),
    AwaitingApproval(Uuid),
}

/// Build a provider request from the current messages + tool registry.
#[must_use]
pub fn build_request(
    model: &str,
    messages: &[ProviderMessage],
    tools: &ToolRegistry,
) -> ProviderRequest {
    ProviderRequest {
        model: model.to_string(),
        messages: messages.to_vec(),
        tools: tools.schemas(),
        tool_choice: if tools.is_empty() {
            None
        } else {
            Some("auto".to_string())
        },
    }
}

/// Map a provider error to a server error (502 for upstream/configuration).
#[must_use]
pub fn map_provider_err(e: ProviderError) -> ServerError {
    match e {
        ProviderError::Http { status, body } => {
            ServerError::Downstream(format!("upstream returned {status}: {body}"))
        }
        ProviderError::InvalidResponse(m) => {
            ServerError::Downstream(format!("invalid upstream response: {m}"))
        }
        ProviderError::ModelNotFound(m) => ServerError::NotFound(m),
        ProviderError::NotConfigured(m) => {
            ServerError::Downstream(format!("provider not configured: {m}"))
        }
        ProviderError::Upstream(m) => ServerError::Downstream(m),
    }
}

/// Run the turn loop, starting from a pre-flighted first stream (so the caller
/// surfaces initial provider errors as 502 before the SSE response begins).
/// Forwards text deltas to `tx` (SSE) and `emit` (realtime), and appends durable
/// tool events to the log.
pub async fn run_turn(
    provider: Arc<dyn Provider>,
    first_stream: BoxStream<'static, Result<Delta, ProviderError>>,
    tools: &ToolRegistry,
    approvals: &ApprovalService,
    events: &dyn EventLogStore,
    model: &str,
    messages: Vec<ProviderMessage>,
    ctx: &TurnContext,
    tx: Option<&UnboundedSender<Delta>>,
    emit: Option<&RealtimeEmit>,
) -> Result<TurnOutcome, LoopError> {
    let mut messages = messages;
    let mut content = String::new();
    let mut finish_reason = None;
    let mut pending_approval = None;
    let mut current_stream = first_stream;

    for step in 0..MAX_STEPS {
        let (step_content, tool_calls, finish) = collect_step(current_stream, tx, emit).await?;
        content.push_str(&step_content);
        finish_reason = finish;

        if tool_calls.is_empty() {
            break;
        }

        events
            .append_event(
                ctx.session_id,
                "tool/call",
                json!({ "calls": tool_calls.iter().map(|c| json!({"id": c.id, "name": c.name, "arguments": c.arguments})).collect::<Vec<_>>() }),
            )
            .await?;

        messages.push(ProviderMessage {
            role: "assistant".to_string(),
            content: step_content.clone(),
            tool_calls: Some(tool_calls.clone()),
            tool_call_id: None,
        });

        for call in &tool_calls {
            match execute_tool(tools, approvals, call, ctx).await? {
                ExecOutcome::Done(result) => {
                    events
                        .append_event(
                            ctx.session_id,
                            "tool/result",
                            json!({ "call_id": call.id, "content": result.content }),
                        )
                        .await?;
                    messages.push(ProviderMessage {
                        role: "tool".to_string(),
                        content: result.text,
                        tool_calls: None,
                        tool_call_id: Some(call.id.clone()),
                    });
                }
                ExecOutcome::AwaitingApproval(id) => {
                    pending_approval = Some(id);
                    return Ok(TurnOutcome {
                        content,
                        finish_reason,
                        pending_approval,
                    });
                }
            }
        }

        if step + 1 >= MAX_STEPS {
            break;
        }
        current_stream = provider
            .stream(build_request(model, &messages, tools))
            .await?;
    }

    Ok(TurnOutcome {
        content,
        finish_reason,
        pending_approval,
    })
}

/// Accumulate one model step: text, assembled tool calls, and finish reason.
/// Forwards each delta to `tx` and non-empty text to `emit`.
async fn collect_step(
    mut stream: BoxStream<'static, Result<Delta, ProviderError>>,
    tx: Option<&UnboundedSender<Delta>>,
    emit: Option<&RealtimeEmit>,
) -> Result<(String, Vec<ToolCall>, Option<String>), ProviderError> {
    let mut content = String::new();
    let mut finish_reason = None;
    let mut fragments: HashMap<usize, (Option<String>, Option<String>, String)> = HashMap::new();

    while let Some(item) = stream.next().await {
        match item {
            Ok(delta) => {
                let text = delta.content.clone().unwrap_or_default();
                content.push_str(&text);
                if delta.finish_reason.is_some() {
                    finish_reason.clone_from(&delta.finish_reason);
                }
                for tc in &delta.tool_calls {
                    let entry = fragments
                        .entry(tc.index)
                        .or_insert_with(|| (None, None, String::new()));
                    if let Some(id) = &tc.id {
                        entry.0 = Some(id.clone());
                    }
                    if let Some(name) = &tc.name {
                        entry.1 = Some(name.clone());
                    }
                    if let Some(args) = &tc.arguments {
                        entry.2.push_str(args);
                    }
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

    let mut indices: Vec<usize> = fragments.keys().copied().collect();
    indices.sort_unstable();
    let tool_calls = indices
        .into_iter()
        .map(|i| {
            let (id, name, arguments) = fragments.remove(&i).unwrap_or_default();
            ToolCall {
                id: id.unwrap_or_default(),
                name: name.unwrap_or_default(),
                arguments,
            }
        })
        .collect();

    Ok((content, tool_calls, finish_reason))
}

async fn execute_tool(
    tools: &ToolRegistry,
    approvals: &ApprovalService,
    call: &ToolCall,
    ctx: &TurnContext,
) -> Result<ExecOutcome, ServerError> {
    let tool = tools
        .get(&call.name)
        .ok_or_else(|| ServerError::Downstream(format!("tool not found: {}", call.name)))?;
    let args: Value = if call.arguments.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(&call.arguments)
            .map_err(|e| ServerError::Downstream(format!("invalid tool arguments: {e}")))?
    };
    let tctx = ToolContext {
        user_id: ctx.user_id,
        session_id: ctx.session_id,
        message_id: ctx.assistant_id,
        requester_sid: ctx.requester_sid.clone(),
    };

    // Capability-registry boundary: the policy decides before any execution.
    match tools.policy_for(&call.name, ctx.permission_mode) {
        Some(ApprovalPolicy::Deny) => return Ok(ExecOutcome::Done(blocked_result(&call.name))),
        Some(ApprovalPolicy::Ask) => {
            let approval = approvals
                .request(
                    ctx.session_id,
                    None,
                    Some(call.id.clone()),
                    ctx.user_id,
                    &call.name,
                    None,
                    None,
                )
                .await?;
            return Ok(ExecOutcome::AwaitingApproval(approval.id));
        }
        _ => {}
    }

    match tool.execute(args, &tctx).await {
        Ok(result) => Ok(ExecOutcome::Done(result)),
        Err(ToolError::ApprovalRequired) => {
            let approval = approvals
                .request(
                    ctx.session_id,
                    None,
                    Some(call.id.clone()),
                    ctx.user_id,
                    &call.name,
                    None,
                    None,
                )
                .await?;
            Ok(ExecOutcome::AwaitingApproval(approval.id))
        }
        Err(e) => Err(ServerError::Downstream(e.to_string())),
    }
}

/// A `Deny`-policy result: never executed, but the model still receives a
/// blocked tool result so the turn can recover.
fn blocked_result(name: &str) -> ToolResult {
    ToolResult {
        content: json!({ "error": "blocked by policy", "tool": name }),
        text: format!("tool '{name}' was blocked by the approval policy"),
    }
}
