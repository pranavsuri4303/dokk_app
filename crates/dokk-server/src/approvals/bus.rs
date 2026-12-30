//! In-process approval decision channel: bridges the ACP connector's
//! `session/request_permission` wait to the HTTP decide/cancel handlers.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::oneshot;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalDecision {
    Allowed,
    Rejected,
    Cancelled,
}

#[derive(Default)]
pub struct ApprovalBus {
    waiters: Arc<Mutex<HashMap<Uuid, oneshot::Sender<ApprovalDecision>>>>,
}

impl ApprovalBus {
    pub fn register(&self, id: Uuid) -> oneshot::Receiver<ApprovalDecision> {
        let (tx, rx) = oneshot::channel();
        self.waiters
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(id, tx);
        rx
    }

    pub fn notify(&self, id: Uuid, decision: ApprovalDecision) {
        if let Some(tx) = self
            .waiters
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&id)
        {
            let _ = tx.send(decision);
        }
    }
}

static BUS: std::sync::OnceLock<ApprovalBus> = std::sync::OnceLock::new();

pub fn bus() -> &'static ApprovalBus {
    BUS.get_or_init(ApprovalBus::default)
}
