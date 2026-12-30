//! Wire types for the `tools` domain (contract: `docs/api/domains/tools.json`).
//!
//! `ToolServer` timestamps are RFC3339 timestamptz strings — Dokk normalization;
//! the vendor synthesizes Unix-second integers at read time (`routers/tools.py:236-237`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One MCP tool server row — contract schema `ToolServerResponse`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ToolServer {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub config: Option<Value>,
    /// RFC3339 timestamptz.
    pub created_at: String,
    /// RFC3339 timestamptz.
    pub updated_at: String,
}

/// Body for `POST /api/v1/tools/servers` — contract schema `CreateToolServerRequest`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ToolCreateForm {
    pub name: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<Value>,
}

/// Patch body for `POST /api/v1/tools/servers/{id}/update` — contract schema
/// `UpdateToolServerRequest`.
///
/// Only present fields are applied; omitted fields leave the row unchanged.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[allow(missing_docs)]
pub struct ToolUpdateForm {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<Value>,
}
