//! JSON-RPC 2.0 message shapes and newline-delimited framing (MCP stdio).
#![allow(missing_docs, clippy::missing_errors_doc)]

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{DiscoveredTool, McpError, ToolCallOutcome};

#[derive(Debug, Clone, Serialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: &'static str,
    pub id: Value,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct JsonRpcResponse {
    #[serde(default)]
    pub jsonrpc: Option<String>,
    pub id: Value,
    #[serde(default)]
    pub result: Option<Value>,
    #[serde(default)]
    pub error: Option<JsonRpcError>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct JsonRpcError {
    pub code: i64,
    pub message: String,
}

#[must_use]
pub fn request(id: u64, method: impl Into<String>, params: Value) -> JsonRpcRequest {
    JsonRpcRequest {
        jsonrpc: "2.0",
        id: Value::from(id),
        method: method.into(),
        params: Some(params),
    }
}

#[must_use]
pub fn notification(method: impl Into<String>, params: Value) -> JsonRpcRequest {
    JsonRpcRequest {
        jsonrpc: "2.0",
        id: Value::Null,
        method: method.into(),
        params: Some(params),
    }
}

/// # Panics
/// Panics if the request cannot be serialized (it is a plain JSON struct).
#[must_use]
pub fn encode_frame(req: &JsonRpcRequest) -> Vec<u8> {
    let mut buf = serde_json::to_vec(req).expect("json-rpc request serializes");
    buf.push(b'\n');
    buf
}

/// Parse one newline-delimited frame into a response, or `None` for inbound
/// server requests/notifications (which carry `method` and no `id`).
#[must_use]
pub fn decode_response_line(line: &[u8]) -> Option<JsonRpcResponse> {
    let value: Value = serde_json::from_slice(line).ok()?;
    if value.get("method").is_some() {
        return None;
    }
    serde_json::from_value(value).ok()
}

#[must_use]
pub fn parse_response_bytes(bytes: &[u8]) -> Option<JsonRpcResponse> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    if value.get("method").is_some() {
        return None;
    }
    serde_json::from_value(value).ok()
}

/// Pick the JSON-RPC response with a matching id out of an SSE body.
#[must_use]
pub fn parse_sse_response(data: &str, expected_id: &Value) -> Option<JsonRpcResponse> {
    for chunk in data.split("\n\n") {
        for line in chunk.lines() {
            let Some(payload) = line.strip_prefix("data:") else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<Value>(payload.trim()) else {
                continue;
            };
            if value.get("method").is_some() || value.get("id") != Some(expected_id) {
                continue;
            }
            if let Ok(resp) = serde_json::from_value::<JsonRpcResponse>(value) {
                return Some(resp);
            }
        }
    }
    None
}

pub fn result_from_response(resp: JsonRpcResponse) -> Result<Value, McpError> {
    if let Some(err) = resp.error {
        return Err(McpError::Rpc {
            code: err.code,
            message: err.message,
        });
    }
    Ok(resp.result.unwrap_or(Value::Null))
}

pub fn parse_tools(result: &Value) -> Result<Vec<DiscoveredTool>, McpError> {
    let tools = result
        .get("tools")
        .and_then(Value::as_array)
        .ok_or_else(|| McpError::Protocol("tools/list result missing tools array".into()))?;
    tools.iter().map(parse_one_tool).collect()
}

fn parse_one_tool(value: &Value) -> Result<DiscoveredTool, McpError> {
    let name = value
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| McpError::Protocol("tool missing name".into()))?
        .to_string();
    let description = value
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let input_schema = value
        .get("inputSchema")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({ "type": "object" }));
    Ok(DiscoveredTool {
        name,
        description,
        input_schema,
        output_schema: value.get("outputSchema").cloned(),
    })
}

pub fn parse_tool_call_result(result: &Value) -> Result<ToolCallOutcome, McpError> {
    let mut text = String::new();
    if let Some(items) = result.get("content").and_then(Value::as_array) {
        for item in items {
            if let Some(t) = item.get("text").and_then(Value::as_str) {
                text.push_str(t);
            }
        }
    }
    Ok(ToolCallOutcome {
        content: result.clone(),
        text,
    })
}
