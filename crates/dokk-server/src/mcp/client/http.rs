//! streamable-http transport: POST JSON-RPC, parse JSON or SSE responses.
#![allow(missing_docs, clippy::missing_errors_doc)]

use async_trait::async_trait;
use serde_json::Value;

use crate::store::McpServerRecord;

use super::jsonrpc::{self, JsonRpcRequest, JsonRpcResponse};
use super::{McpError, McpTransport};

pub struct HttpTransport {
    client: reqwest::Client,
    url: String,
    headers: Vec<(String, String)>,
    next_id: u64,
}

impl HttpTransport {
    pub fn new(record: &McpServerRecord) -> Result<Self, McpError> {
        let url = record
            .url
            .as_deref()
            .filter(|u| !u.is_empty())
            .ok_or_else(|| McpError::Transport("streamable-http requires a url".into()))?
            .to_string();
        Ok(Self {
            client: reqwest::Client::new(),
            url,
            headers: headers_of(record),
            next_id: 0,
        })
    }

    async fn post(&mut self, req: JsonRpcRequest) -> Result<JsonRpcResponse, McpError> {
        let mut builder = self
            .client
            .post(&self.url)
            .header("Accept", "application/json, text/event-stream");
        for (k, v) in &self.headers {
            builder = builder.header(k, v);
        }
        let resp = builder
            .json(&req)
            .send()
            .await
            .map_err(|e| McpError::Transport(e.to_string()))?;
        let status = resp.status();
        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string();
        let body = resp
            .text()
            .await
            .map_err(|e| McpError::Transport(e.to_string()))?;
        if !status.is_success() {
            return Err(McpError::Transport(format!("http {status}")));
        }
        if content_type.contains("text/event-stream") {
            jsonrpc::parse_sse_response(&body, &req.id)
                .ok_or_else(|| McpError::Protocol("no JSON-RPC response in SSE".into()))
        } else {
            jsonrpc::parse_response_bytes(body.as_bytes())
                .ok_or_else(|| McpError::Protocol("invalid JSON-RPC response".into()))
        }
    }
}

#[async_trait]
impl McpTransport for HttpTransport {
    async fn request(&mut self, method: &str, params: Value) -> Result<Value, McpError> {
        let id = self.next_id;
        self.next_id += 1;
        let resp = self.post(jsonrpc::request(id, method, params)).await?;
        jsonrpc::result_from_response(resp)
    }

    async fn notify(&mut self, method: &str, params: Value) -> Result<(), McpError> {
        let _ = self.post(jsonrpc::notification(method, params)).await?;
        Ok(())
    }

    async fn close(&mut self) -> Result<(), McpError> {
        Ok(())
    }
}

fn headers_of(record: &McpServerRecord) -> Vec<(String, String)> {
    record
        .config
        .as_ref()
        .and_then(|c| c.get("headers"))
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}
