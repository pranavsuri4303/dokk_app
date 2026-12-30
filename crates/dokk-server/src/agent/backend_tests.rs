//! Backend-seam unit tests: selection, native execution, and a fake backend
//! proving every backend drives the same `execute` seam + event-log boundary.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::json;
use tokio::sync::mpsc::UnboundedSender;
use uuid::Uuid;

use crate::acp::PermissionMode;
use crate::agent::backend::{
    acp_agent_for_model, AgentBackend, BackendError, BackendSelection, TurnRequest,
};
use crate::agent::r#loop::TurnOutcome;
use crate::approvals::service::ApprovalService;
use crate::completions::providers::{Delta, Provider, ProviderMessage};
use crate::completions::sse::RealtimeEmit;
use crate::infra::{MockApprovalStore, MockEventLogStore, MockRealtimeHandle};
use crate::store::{EventLogStore, ModelRecord};

fn turn_request() -> TurnRequest {
    TurnRequest {
        model: "demo:assistant".into(),
        user_id: Uuid::now_v7(),
        session_id: Uuid::now_v7(),
        assistant_id: Uuid::now_v7(),
        requester_sid: Some("sid-1".into()),
        permission_mode: PermissionMode::Supervised,
    }
}

fn approvals() -> ApprovalService {
    ApprovalService::new(
        Arc::new(MockApprovalStore::default()),
        Arc::new(MockRealtimeHandle::default()),
    )
}

fn model(base: &str, acp: serde_json::Value) -> ModelRecord {
    ModelRecord {
        id: "m".into(),
        user_id: Some(Uuid::now_v7()),
        base_model_id: Some(base.into()),
        name: "ACP".into(),
        meta: Some(acp),
        params: None,
        is_active: true,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    }
}

#[test]
fn acp_agent_for_model_selects_acp_prefix_only() {
    let acp = json!({
        "acp": { "command": "claude", "args": ["--demo"], "display_name": "Claude", "cwd": "/tmp" }
    });
    let agent = acp_agent_for_model(&model("acp:claude", acp.clone())).expect("acp model");
    assert_eq!(agent.command, "claude");
    assert_eq!(agent.args, vec!["--demo".to_string()]);
    assert_eq!(agent.display_name, "Claude");
    assert_eq!(agent.cwd.as_deref(), Some("/tmp"));

    assert!(acp_agent_for_model(&model("gpt-4", acp.clone())).is_none());
    assert!(acp_agent_for_model(&model("acp:claude", json!({}))).is_none());
}

#[tokio::test]
async fn native_backend_produces_turn_outcome() {
    let provider = crate::completions::providers::DemoProvider::new();
    let tools = crate::agent::tool::ToolRegistry::default();
    let first_stream = provider
        .stream(crate::agent::r#loop::build_request(
            "demo:assistant",
            &[] as &[ProviderMessage],
            &tools,
        ))
        .await
        .unwrap();
    let backend = BackendSelection::Native {
        provider: Arc::new(provider),
        first_stream,
        tools,
        messages: Vec::new(),
    };
    let events = Arc::new(MockEventLogStore::default());
    let approvals = approvals();
    let req = turn_request();

    let outcome = Box::new(backend)
        .execute(&req, None, None, &approvals, events.as_ref())
        .await
        .expect("native backend executes");
    assert!(outcome.content.contains("offline demo provider"));
    assert_eq!(outcome.finish_reason.as_deref(), Some("stop"));
    assert!(outcome.pending_approval.is_none());
}

/// A fake backend proves the seam is one interface: it appends to the same
/// event log and returns the same unified outcome type as the native loop.
struct FakeBackend;

#[async_trait]
impl AgentBackend for FakeBackend {
    async fn execute(
        self: Box<Self>,
        req: &TurnRequest,
        _tx: Option<&UnboundedSender<Delta>>,
        _emit: Option<&RealtimeEmit>,
        _approvals: &ApprovalService,
        events: &dyn EventLogStore,
    ) -> Result<TurnOutcome, BackendError> {
        events
            .append_event(
                req.session_id,
                "turn/finished",
                json!({ "backend": "fake" }),
            )
            .await
            .map_err(|e| BackendError::Acp(e.to_string()))?;
        Ok(TurnOutcome {
            content: "fake reply".into(),
            finish_reason: Some("stop".into()),
            pending_approval: None,
        })
    }
}

#[tokio::test]
async fn fake_backend_appends_events_through_the_same_seam() {
    let events = Arc::new(MockEventLogStore::default());
    let approvals = approvals();
    let req = turn_request();

    let outcome = Box::new(FakeBackend)
        .execute(&req, None, None, &approvals, events.as_ref())
        .await
        .expect("fake backend executes");

    assert_eq!(outcome.content, "fake reply");
    assert_eq!(outcome.finish_reason.as_deref(), Some("stop"));
    let logged = events.list_events(req.session_id, None).await.unwrap();
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].kind, "turn/finished");
    assert_eq!(logged[0].session_id, req.session_id);
}
