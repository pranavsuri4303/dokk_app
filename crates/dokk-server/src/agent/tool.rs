//! Model-facing tool seam (Wave 1). A tool is a typed capability contract with a
//! JSON schema and a canonical JSON result; execution stays server-side (R8).
#![allow(missing_docs)]

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use uuid::Uuid;

use crate::acp::PermissionMode;
use crate::completions::providers::types::ToolSchema;

use super::capability::{ApprovalPolicy, Capability, CapabilityRegistry, CapabilitySource};

/// Execution context handed to a tool at call time.
#[derive(Debug, Clone)]
pub struct ToolContext {
    pub user_id: Uuid,
    pub session_id: Uuid,
    pub message_id: Uuid,
    pub requester_sid: Option<String>,
}

/// A tool's canonical result: `content` is the lossless JSON persisted to the
/// event log; `text` is what the next model request sees.
#[derive(Debug, Clone)]
pub struct ToolResult {
    pub content: Value,
    pub text: String,
}

/// Tool execution error. `ApprovalRequired`/`ApprovalRejected` carry no payload —
/// the approval service owns the ask/resume flow.
#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error("tool not found: {0}")]
    NotFound(String),
    #[error("invalid arguments: {0}")]
    InvalidArguments(String),
    #[error("execution failed: {0}")]
    Execution(String),
    #[error("approval required")]
    ApprovalRequired,
    #[error("approval rejected")]
    ApprovalRejected,
}

/// A model-facing tool (the seam DSH calls `ctx.tools`).
#[async_trait]
pub trait Tool: Send + Sync {
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    /// JSON Schema for the tool's `parameters` object.
    fn parameters_schema(&self) -> Value;
    /// The full OpenAI-shaped tool schema exposed to the model.
    fn schema(&self) -> ToolSchema {
        ToolSchema {
            name: self.name().to_string(),
            description: self.description().to_string(),
            parameters: self.parameters_schema(),
        }
    }

    /// Capability source; defaults to native. MCP adapters override this.
    fn source(&self) -> CapabilitySource {
        CapabilitySource::Native
    }

    /// Declared approval policy; defaults to `Auto`. Tools that need a durable
    /// approval (or MCP adapters) override this.
    fn policy(&self) -> ApprovalPolicy {
        ApprovalPolicy::Auto
    }

    async fn execute(&self, args: Value, ctx: &ToolContext) -> Result<ToolResult, ToolError>;
}

/// A name-keyed registry of model-facing tools, each also registered as an
/// inspectable capability.
#[derive(Default)]
pub struct ToolRegistry {
    tools: HashMap<String, Arc<dyn Tool>>,
    capabilities: CapabilityRegistry,
}

impl ToolRegistry {
    pub fn register(&mut self, tool: Arc<dyn Tool>) {
        self.capabilities.register(Capability {
            name: tool.name().to_string(),
            description: tool.description().to_string(),
            source: tool.source(),
            parameters: tool.parameters_schema(),
            policy: tool.policy(),
        });
        self.tools.insert(tool.name().to_string(), tool);
    }

    #[must_use]
    pub fn get(&self, name: &str) -> Option<Arc<dyn Tool>> {
        self.tools.get(name).cloned()
    }

    #[must_use]
    pub fn schemas(&self) -> Vec<ToolSchema> {
        self.tools.values().map(|t| t.schema()).collect()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }

    /// Inspect registered capabilities (name/source/policy/schema) without
    /// executing anything.
    #[must_use]
    pub fn capabilities(&self) -> &CapabilityRegistry {
        &self.capabilities
    }

    /// Effective approval policy for a named capability under `mode`;
    /// `None` when the tool is unknown.
    #[must_use]
    pub fn policy_for(&self, name: &str, mode: PermissionMode) -> Option<ApprovalPolicy> {
        self.capabilities.policy_for(name, mode)
    }
}
