//! MCP client: JSON-RPC over two transports (stdio + streamable-HTTP).
#![allow(missing_docs, clippy::missing_errors_doc)]

pub mod http;
pub mod jsonrpc;
pub mod session;
pub mod stdio;

pub use session::McpSession;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::store::McpServerRecord;

#[derive(Debug, Clone, thiserror::Error)]
pub enum McpError {
    #[error("no live connection")]
    NotConnected,
    #[error("transport: {0}")]
    Transport(String),
    #[error("protocol: {0}")]
    Protocol(String),
    #[error("rpc error {code}: {message}")]
    Rpc { code: i64, message: String },
}

#[async_trait]
pub trait McpTransport: Send {
    async fn request(&mut self, method: &str, params: Value) -> Result<Value, McpError>;
    async fn notify(&mut self, method: &str, params: Value) -> Result<(), McpError>;
    async fn close(&mut self) -> Result<(), McpError>;
}

pub trait TransportFactory: Send + Sync {
    fn build(&self, record: &McpServerRecord) -> Result<Box<dyn McpTransport>, McpError>;
}

#[derive(Default)]
pub struct DefaultTransportFactory;

impl TransportFactory for DefaultTransportFactory {
    fn build(&self, record: &McpServerRecord) -> Result<Box<dyn McpTransport>, McpError> {
        build_transport(record)
    }
}

pub fn build_transport(record: &McpServerRecord) -> Result<Box<dyn McpTransport>, McpError> {
    match record.transport.as_str() {
        "stdio" => Ok(Box::new(stdio::StdioTransport::spawn(record)?)),
        "streamable-http" => Ok(Box::new(http::HttpTransport::new(record)?)),
        other => Err(McpError::Transport(format!("unknown transport: {other}"))),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiscoveredTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_schema: Option<Value>,
}

#[derive(Debug, Clone)]
pub struct ToolCallOutcome {
    pub content: Value,
    pub text: String,
}
