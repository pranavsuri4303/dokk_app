//! HTTP request/response DTOs for the managed MCP fleet surface.
#![allow(missing_docs)]

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::store::McpServerRecord;

/// DSH connection-status union plus manager-owned conditions (exact slice
/// values). The live client lane publishes the full union; until then an
/// enabled row reads `connecting` (attempt 0) and a disabled row `disabled`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum McpServerState {
    Closed,
    WaitingCredentials,
    WaitingAuthorization,
    Connecting,
    Connected,
    Reconnecting,
    Failed,
    Disabled,
}

fn default_enabled() -> bool {
    true
}

/// Register one managed MCP server (flat, like DSH's `McpManagedServerEntry`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMcpServerRequest {
    pub name: String,
    pub transport: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Option<Value>,
    #[serde(default)]
    pub env: Option<Value>,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub config: Option<Value>,
}

/// Partial update body: only fields present are applied.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMcpServerRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub transport: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Option<Value>,
    #[serde(default)]
    pub env: Option<Value>,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub config: Option<Value>,
}

/// Runtime status read (`GET /status`). `state` is the only required field;
/// the live client lane supplies the state-specific optional fields.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServerStatusView {
    pub state: McpServerState,
}

/// Client-visible managed MCP server projection plus current runtime status.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServerView {
    pub id: Uuid,
    pub name: String,
    pub transport: String,
    pub enabled: bool,
    pub url: Option<String>,
    pub command: Option<String>,
    pub args: Option<Value>,
    pub env: Option<Value>,
    pub cwd: Option<String>,
    pub config: Option<Value>,
    pub status: McpServerStatusView,
}

/// One discovered MCP tool (read-only discovery; the live client lane fills
/// this in). `publicName` is the deterministic `mcp__<server>__<tool>` name.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpToolView {
    pub name: String,
    pub public_name: String,
    pub description: String,
    pub input_schema: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_schema: Option<Value>,
}

/// Placeholder runtime state until the live client lands: an enabled row has
/// no published status (DSH falls back to `connecting`, attempt 0); a disabled
/// row reports `disabled`.
#[must_use]
pub fn status_state(enabled: bool) -> McpServerState {
    if enabled {
        McpServerState::Connecting
    } else {
        McpServerState::Disabled
    }
}

#[must_use]
pub fn view(record: &McpServerRecord) -> McpServerView {
    McpServerView {
        id: record.id,
        name: record.name.clone(),
        transport: record.transport.clone(),
        enabled: record.enabled,
        url: record.url.clone(),
        command: record.command.clone(),
        args: record.args.clone(),
        env: record.env.clone(),
        cwd: record.cwd.clone(),
        config: record.config.clone(),
        status: McpServerStatusView {
            state: status_state(record.enabled),
        },
    }
}
