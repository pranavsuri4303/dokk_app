//! ACP session actor: one Dokk thread ↔ one agent process. Spawns the agent,
//! runs initialize → session/new → session/prompt, streams updates, and bridges
//! `session/request_permission` into durable approvals.

use std::time::Duration;
use uuid::Uuid;

use serde_json::{json, Value};

use crate::approvals::bus::{bus, ApprovalDecision};
use crate::approvals::service::ApprovalService;
use crate::completions::providers::Delta;
use crate::completions::sse::RealtimeEmit;
use crate::store::EventLogStore;

use super::protocol::{self, parse_permission, parse_update, SessionUpdate};
use super::transport::AcpProcess;

/// A local ACP command: executable + literal args + display name.
#[derive(Debug, Clone)]
pub struct AcpAgent {
    pub command: String,
    pub args: Vec<String>,
    pub display_name: String,
    pub cwd: Option<String>,
}

/// Final result of an ACP turn.
pub struct AcpTurnOutcome {
    pub content: String,
    pub finish_reason: Option<String>,
}

/// Per-thread permission mode (T3 Code semantics, Dokk defaults to Supervised).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionMode {
    /// Ask on every non-read action.
    Supervised,
    /// Auto-allow in-workspace edit/delete/move; ask on commands and everything else.
    AutoAcceptEdits,
    /// Auto-allow (provider's own review decides).
    Auto,
    /// Auto-allow commands and edits without prompts.
    FullAccess,
}

impl PermissionMode {
    /// Resolve from an optional wire string; `None`/unknown → [`Self::Supervised`].
    #[must_use]
    pub fn resolve(value: Option<&str>) -> Self {
        match value {
            Some("auto-accept-edits") => Self::AutoAcceptEdits,
            Some("auto") => Self::Auto,
            Some("full-access") => Self::FullAccess,
            _ => Self::Supervised,
        }
    }
}

/// Run one ACP session for a single prompt. Streams text deltas to `tx` (SSE)
/// and `emit` (realtime), emits tool events, and answers permission requests
/// through the durable approval service.
///
/// # Errors
/// Returns a string error on spawn/IO/approval failures.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub async fn run_acp_session(
    agent: &AcpAgent,
    user_query: &str,
    user_id: Uuid,
    session_id: Uuid,
    mode: PermissionMode,
    tx: Option<&tokio::sync::mpsc::UnboundedSender<Delta>>,
    emit: Option<&RealtimeEmit>,
    approvals: &ApprovalService,
    events: &dyn EventLogStore,
) -> Result<AcpTurnOutcome, String> {
    let mut proc = AcpProcess::spawn(&agent.command, &agent.args, agent.cwd.as_deref())
        .map_err(|e| format!("failed to spawn ACP agent '{}': {e}", agent.command))?;

    let mut next_id: u64 = 1;

    // initialize (v2 preview; the bundled demo agent accepts it).
    let init_id = next_id;
    next_id += 1;
    proc.send(&protocol::request(
        init_id,
        "initialize",
        json!({
            "protocolVersion": 2,
            "capabilities": {},
            "info": { "name": "dokk", "version": "0.1.0" }
        }),
    ))
    .await
    .map_err(|e| e.to_string())?;
    let _init = proc.read_response(init_id).await?;

    // session/new.
    let cwd = agent.cwd.clone().unwrap_or_else(|| ".".to_string());
    let new_id = next_id;
    next_id += 1;
    proc.send(&protocol::request(
        new_id,
        "session/new",
        json!({ "cwd": cwd, "mcpServers": [] }),
    ))
    .await
    .map_err(|e| e.to_string())?;
    let new_resp = proc.read_response(new_id).await?;
    let acp_session_id = new_resp["result"]["sessionId"]
        .as_str()
        .ok_or_else(|| "agent returned no sessionId".to_string())?
        .to_string();

    // session/prompt (v2 returns an insertion ack; updates follow).
    let prompt_id = next_id;
    next_id += 1;
    proc.send(&protocol::request(
        prompt_id,
        "session/prompt",
        json!({ "sessionId": acp_session_id, "prompt": [{ "type": "text", "text": user_query }] }),
    ))
    .await
    .map_err(|e| e.to_string())?;

    let mut content = String::new();
    let mut finish_reason: Option<String> = None;
    loop {
        let Some(msg) = proc.next_line().await.map_err(|e| e.to_string())? else {
            break;
        };
        match msg["method"].as_str().unwrap_or("") {
            "session/update" => match parse_update(&msg) {
                SessionUpdate::MessageChunk { text } => {
                    if !text.is_empty() {
                        content.push_str(&text);
                        if let Some(tx) = tx {
                            let _ = tx.send(Delta::content(text.clone()));
                        }
                        if let Some(emit) = emit {
                            emit.emit_delta(&text).await;
                        }
                    }
                }
                SessionUpdate::ToolCall {
                    call_id,
                    title,
                    name,
                    kind,
                    status,
                    raw_input,
                } => {
                    let tool_name = name
                        .clone()
                        .or_else(|| title.clone())
                        .or_else(|| kind.clone())
                        .unwrap_or_else(|| "tool".to_string());
                    let payload = json!({
                        "callId": call_id,
                        "name": tool_name,
                        "title": title,
                        "kind": kind,
                        "status": status,
                        "rawInput": raw_input,
                    });
                    if let Some(emit) = emit {
                        emit.emit_tool(&payload).await;
                    }
                    let _ = events.append_event(session_id, "tool/call", payload).await;
                }
                SessionUpdate::ToolContent { call_id, text } => {
                    let _ = events
                        .append_event(
                            session_id,
                            "tool/result",
                            json!({ "call_id": call_id, "content": text }),
                        )
                        .await;
                }
                SessionUpdate::State { state, stop_reason } => {
                    if let Some(reason) = stop_reason {
                        finish_reason = Some(reason);
                    }
                    if state.as_deref() == Some("idle") || finish_reason.is_some() {
                        break;
                    }
                }
                SessionUpdate::Ignored => {}
            },
            "session/request_permission" => {
                let outcome =
                    handle_permission(&msg, mode, approvals, user_id, session_id, events).await?;
                proc.send(&outcome).await.map_err(|e| e.to_string())?;
            }
            _ => {}
        }
    }

    let _ = proc
        .send(&protocol::request(
            next_id,
            "session/close",
            json!({ "sessionId": acp_session_id }),
        ))
        .await;
    let _ = proc.kill().await;

    Ok(AcpTurnOutcome {
        content,
        finish_reason,
    })
}

async fn handle_permission(
    msg: &Value,
    mode: PermissionMode,
    approvals: &ApprovalService,
    user_id: Uuid,
    session_id: Uuid,
    events: &dyn EventLogStore,
) -> Result<Value, String> {
    let Some(req) = parse_permission(msg) else {
        return Ok(protocol::response(
            &msg["id"],
            json!({ "outcome": { "outcome": "cancelled" } }),
        ));
    };

    // Auto-approve per the thread mode (fail closed: unknown kinds still ask).
    let auto_allow = match mode {
        PermissionMode::Auto | PermissionMode::FullAccess => true,
        PermissionMode::AutoAcceptEdits => {
            req.subject_type == "tool_call"
                && matches!(req.tool_kind.as_deref(), Some("edit" | "delete" | "move"))
        }
        PermissionMode::Supervised => false,
    };
    if auto_allow {
        let _ = events
            .append_event(
                session_id,
                "approval/decided",
                json!({ "auto": true, "status": "allowed", "tool": req.title }),
            )
            .await;
        return Ok(protocol::response(
            &req.id,
            selected_outcome(&req.options, "allow_once"),
        ));
    }

    let record = approvals
        .request(
            session_id,
            None,
            req.tool_call_id.clone(),
            user_id,
            &req.title,
            Some(req.command.clone()),
            None,
        )
        .await
        .map_err(|e| e.to_string())?;
    let decision_rx = bus().register(record.id);
    let _ = events
        .append_event(
            session_id,
            "approval/request",
            json!({ "id": record.id, "tool": req.title, "command": req.command }),
        )
        .await;

    let timeout = record.expires_at.map_or(Duration::from_secs(600), |exp| {
        let now = chrono::Utc::now();
        exp.signed_duration_since(now)
            .to_std()
            .unwrap_or(Duration::from_secs(600))
    });
    let decision = match tokio::time::timeout(timeout, decision_rx).await {
        Ok(Ok(decision)) => decision,
        Ok(Err(_)) | Err(_) => ApprovalDecision::Cancelled,
    };

    let (result, status) = match decision {
        ApprovalDecision::Allowed => (selected_outcome(&req.options, "allow_once"), "allowed"),
        ApprovalDecision::Rejected => (selected_outcome(&req.options, "reject_once"), "rejected"),
        ApprovalDecision::Cancelled => (
            json!({ "outcome": { "outcome": "cancelled" } }),
            "cancelled",
        ),
    };
    let _ = events
        .append_event(
            session_id,
            "approval/decided",
            json!({ "id": record.id, "status": status }),
        )
        .await;
    Ok(protocol::response(&req.id, result))
}

/// Build a permission response, selecting the agent's option id for `kind`,
/// or cancelling when the agent did not offer it (never fabricate an id).
fn selected_outcome(options: &[(String, String)], kind: &str) -> Value {
    match protocol::option_id_for(options, kind) {
        Some(oid) => json!({ "outcome": { "outcome": "selected", "optionId": oid } }),
        None => json!({ "outcome": { "outcome": "cancelled" } }),
    }
}
