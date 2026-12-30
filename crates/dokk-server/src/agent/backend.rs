//! Unified turn-executing backend seam. Both Dokk's native provider loop and
//! an external ACP agent session implement [`AgentBackend`] and feed the same
//! durable [`EventLogStore`] and [`ApprovalService`] boundary, so the
//! completion route resolves one backend and hands off through one executor.

#![allow(missing_docs, clippy::missing_errors_doc)]

use std::sync::Arc;

use async_trait::async_trait;
use futures::stream::BoxStream;
use tokio::sync::mpsc::UnboundedSender;
use uuid::Uuid;

use crate::acp::{run_acp_session, AcpAgent, PermissionMode};
use crate::approvals::service::ApprovalService;
use crate::completions::providers::{Delta, Provider, ProviderError, ProviderMessage};
use crate::completions::sse::RealtimeEmit;
use crate::store::{EventLogStore, ModelRecord};

use super::r#loop::{run_turn, TurnContext, TurnOutcome};
use super::tool::ToolRegistry;

/// Shared turn inputs. `session_id` is always `chat_id` (rule 3 — never
/// fabricated); the wire `session_id` (socket sid) rides in `requester_sid`.
#[derive(Debug, Clone)]
pub struct TurnRequest {
    pub model: String,
    pub user_id: Uuid,
    pub session_id: Uuid,
    pub assistant_id: Uuid,
    pub requester_sid: Option<String>,
    pub permission_mode: PermissionMode,
}

impl TurnRequest {
    fn turn_context(&self) -> TurnContext {
        TurnContext {
            user_id: self.user_id,
            session_id: self.session_id,
            assistant_id: self.assistant_id,
            requester_sid: self.requester_sid.clone(),
            permission_mode: self.permission_mode,
        }
    }
}

/// A backend failure, normalised across backends for one error-emission path.
#[derive(Debug)]
pub enum BackendError {
    Loop(super::r#loop::LoopError),
    Acp(String),
}

impl From<super::r#loop::LoopError> for BackendError {
    fn from(e: super::r#loop::LoopError) -> Self {
        Self::Loop(e)
    }
}

impl From<String> for BackendError {
    fn from(e: String) -> Self {
        Self::Acp(e)
    }
}

impl std::fmt::Display for BackendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Loop(e) => write!(f, "{e}"),
            Self::Acp(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for BackendError {}

/// The turn-executing backend seam.
#[async_trait]
pub trait AgentBackend: Send {
    /// Execute one turn, forwarding text deltas to `tx` (SSE) and `emit`
    /// (realtime), appending durable events to `events`, and routing `Ask`
    /// approvals through `approvals`. Returns a unified [`TurnOutcome`].
    async fn execute(
        self: Box<Self>,
        req: &TurnRequest,
        tx: Option<&UnboundedSender<Delta>>,
        emit: Option<&RealtimeEmit>,
        approvals: &ApprovalService,
        events: &dyn EventLogStore,
    ) -> Result<TurnOutcome, BackendError>;
}

/// The backend selected for one turn: native provider loop or ACP agent.
pub enum BackendSelection {
    Native {
        provider: Arc<dyn Provider>,
        first_stream: BoxStream<'static, Result<Delta, ProviderError>>,
        tools: ToolRegistry,
        messages: Vec<ProviderMessage>,
    },
    Acp {
        agent: AcpAgent,
        user_query: String,
    },
}

#[async_trait]
impl AgentBackend for BackendSelection {
    async fn execute(
        self: Box<Self>,
        req: &TurnRequest,
        tx: Option<&UnboundedSender<Delta>>,
        emit: Option<&RealtimeEmit>,
        approvals: &ApprovalService,
        events: &dyn EventLogStore,
    ) -> Result<TurnOutcome, BackendError> {
        match *self {
            Self::Native {
                provider,
                first_stream,
                tools,
                messages,
            } => run_turn(
                provider,
                first_stream,
                &tools,
                approvals,
                events,
                &req.model,
                messages,
                &req.turn_context(),
                tx,
                emit,
            )
            .await
            .map_err(BackendError::from),
            Self::Acp { agent, user_query } => {
                let outcome = run_acp_session(
                    &agent,
                    &user_query,
                    req.user_id,
                    req.session_id,
                    req.permission_mode,
                    tx,
                    emit,
                    approvals,
                    events,
                )
                .await?;
                Ok(TurnOutcome {
                    content: outcome.content,
                    finish_reason: outcome.finish_reason,
                    pending_approval: None,
                })
            }
        }
    }
}

/// Parse an ACP agent config from a model whose `base_model_id` starts with
/// `acp:` (a local ACP command carried in `meta.acp`).
#[must_use]
pub fn acp_agent_for_model(model: &ModelRecord) -> Option<AcpAgent> {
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
