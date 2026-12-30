//! MCP session: initialize → tools/list → tools/call over any transport.
#![allow(missing_docs, clippy::missing_errors_doc)]

use serde_json::{json, Value};

use super::jsonrpc::{parse_tool_call_result, parse_tools};
use super::{DiscoveredTool, McpError, McpTransport, ToolCallOutcome};

pub const PROTOCOL_VERSION: &str = "2024-11-05";

pub struct McpSession {
    transport: Box<dyn McpTransport>,
}

impl McpSession {
    #[must_use]
    pub fn new(transport: Box<dyn McpTransport>) -> Self {
        Self { transport }
    }

    pub async fn initialize(&mut self) -> Result<(), McpError> {
        let params = json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": { "name": "dokk", "version": env!("CARGO_PKG_VERSION") }
        });
        self.transport.request("initialize", params).await?;
        self.transport
            .notify("notifications/initialized", json!({}))
            .await
    }

    pub async fn list_tools(&mut self) -> Result<Vec<DiscoveredTool>, McpError> {
        let result = self.transport.request("tools/list", json!({})).await?;
        parse_tools(&result)
    }

    pub async fn call_tool(
        &mut self,
        name: &str,
        args: Value,
    ) -> Result<ToolCallOutcome, McpError> {
        let result = self
            .transport
            .request("tools/call", json!({ "name": name, "arguments": args }))
            .await?;
        parse_tool_call_result(&result)
    }

    pub async fn close(&mut self) -> Result<(), McpError> {
        self.transport.close().await
    }
}
