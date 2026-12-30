//! Register live MCP tools into the agent tool registry (S2 wiring seam).
#![allow(missing_docs)]

use std::sync::Arc;

use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::agent::capability::{ApprovalPolicy, CapabilitySource};
use crate::agent::tool::{Tool, ToolContext, ToolError, ToolRegistry, ToolResult};

use super::client::{DiscoveredTool, McpError};
use super::runtime::McpRuntime;

const NAME_MAX: usize = 64;

/// Deterministic model-facing name `mcp__<server>__<tool>`; a 12-hex-char
/// SHA-256 suffix is appended when sanitising or 64-char truncation changes it.
#[must_use]
pub fn public_tool_name(server: &str, raw: &str) -> String {
    let base = format!("mcp__{server}__{raw}");
    let sanitised = sanitise(&base);
    let truncated = if sanitised.len() > NAME_MAX {
        sanitised[..NAME_MAX].to_string()
    } else {
        sanitised.clone()
    };
    if truncated == base {
        truncated
    } else {
        format!("{truncated}__{}", hex12(&sha256(&base)))
    }
}

fn sanitise(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn sha256(s: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(s.as_bytes());
    hasher.finalize().into()
}

fn hex12(digest: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(12);
    for byte in digest.iter().take(6) {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Bridges the live MCP fleet into the agent [`ToolRegistry`].
pub struct McpToolProvider {
    runtime: Arc<McpRuntime>,
}

impl McpToolProvider {
    #[must_use]
    pub fn new(runtime: Arc<McpRuntime>) -> Self {
        Self { runtime }
    }

    /// Register one tool per connected server's discovered tool generation.
    pub fn register_all(&self, registry: &mut ToolRegistry) -> usize {
        let mut count = 0;
        for (server_id, server_name, tools) in self.runtime.list_connected() {
            for tool in tools {
                registry.register(Arc::new(McpToolAdapter::new(
                    Arc::clone(&self.runtime),
                    server_id,
                    &server_name,
                    tool,
                )));
                count += 1;
            }
        }
        count
    }
}

/// Mount the user's enabled MCP servers (lazily, no forced reconnect) and
/// register every discovered tool into the turn's tool registry.
pub async fn register_user_tools(
    store: &Arc<dyn crate::store::McpServerStore>,
    user_id: Uuid,
    tools: &mut ToolRegistry,
) {
    let runtime = super::runtime::global();
    if let Ok(servers) = store.list(user_id).await {
        for server in servers.into_iter().filter(|server| server.enabled) {
            runtime.ensure_mounted(&server, false);
        }
    }
    McpToolProvider::new(Arc::clone(runtime)).register_all(tools);
}

struct McpToolAdapter {
    name: &'static str,
    description: &'static str,
    parameters: Value,
    runtime: Arc<McpRuntime>,
    server_id: Uuid,
    raw_name: String,
}

impl McpToolAdapter {
    fn new(
        runtime: Arc<McpRuntime>,
        server_id: Uuid,
        server_name: &str,
        tool: DiscoveredTool,
    ) -> Self {
        let name = Box::leak(public_tool_name(server_name, &tool.name).into_boxed_str());
        let description = Box::leak(tool.description.into_boxed_str());
        Self {
            name,
            description,
            parameters: tool.input_schema,
            runtime,
            server_id,
            raw_name: tool.name,
        }
    }
}

#[async_trait::async_trait]
impl Tool for McpToolAdapter {
    fn name(&self) -> &'static str {
        self.name
    }

    fn description(&self) -> &'static str {
        self.description
    }

    fn parameters_schema(&self) -> Value {
        self.parameters.clone()
    }

    fn source(&self) -> CapabilitySource {
        CapabilitySource::Mcp
    }

    fn policy(&self) -> ApprovalPolicy {
        ApprovalPolicy::Ask
    }

    async fn execute(&self, args: Value, _ctx: &ToolContext) -> Result<ToolResult, ToolError> {
        let outcome = self
            .runtime
            .call_tool(self.server_id, &self.raw_name, args)
            .await
            .map_err(|e| match e {
                McpError::Rpc { code, message } => {
                    ToolError::Execution(format!("rpc {code}: {message}"))
                }
                other => ToolError::Execution(other.to_string()),
            })?;
        Ok(ToolResult {
            content: outcome.content,
            text: outcome.text,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::public_tool_name;

    #[test]
    fn public_tool_name_is_plain_when_safe() {
        assert_eq!(
            public_tool_name("filesystem", "read_file"),
            "mcp__filesystem__read_file"
        );
    }

    #[test]
    fn public_tool_name_hashes_after_sanitising_and_truncating() {
        let a = public_tool_name("my server", "read file");
        assert_eq!(a, public_tool_name("my server", "read file"));
        assert!(a.starts_with("mcp__my_server__read_file__"));
        assert_eq!(a.len(), "mcp__my_server__read_file".len() + 2 + 12);

        let long = public_tool_name(&"s".repeat(30), &"t".repeat(40));
        assert_eq!(long, public_tool_name(&"s".repeat(30), &"t".repeat(40)));
        assert_eq!(long.len(), 64 + 2 + 12);
        assert!(long.starts_with("mcp__"));
    }
}
