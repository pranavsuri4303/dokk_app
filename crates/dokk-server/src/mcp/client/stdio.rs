//! stdio transport: spawn command/args/env/cwd, newline-delimited JSON-RPC.
#![allow(missing_docs, clippy::missing_errors_doc)]

use std::process::Stdio;

use async_trait::async_trait;
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};
use tokio::task::JoinHandle;

use crate::store::McpServerRecord;

use super::jsonrpc::{self, JsonRpcRequest, JsonRpcResponse};
use super::{McpError, McpTransport};

pub struct FramedClient<R, W> {
    reader: BufReader<R>,
    writer: W,
    next_id: u64,
}

impl<R, W> FramedClient<R, W>
where
    R: AsyncRead + Unpin + Send,
    W: AsyncWrite + Unpin + Send,
{
    #[must_use]
    pub fn new(reader: R, writer: W) -> Self {
        Self {
            reader: BufReader::new(reader),
            writer,
            next_id: 0,
        }
    }

    pub async fn request(&mut self, method: &str, params: Value) -> Result<Value, McpError> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(jsonrpc::request(id, method, params)).await?;
        jsonrpc::result_from_response(self.read_response().await?)
    }

    pub async fn notify(&mut self, method: &str, params: Value) -> Result<(), McpError> {
        self.send(jsonrpc::notification(method, params)).await
    }

    async fn send(&mut self, req: JsonRpcRequest) -> Result<(), McpError> {
        let frame = jsonrpc::encode_frame(&req);
        self.writer
            .write_all(&frame)
            .await
            .map_err(|e| McpError::Transport(e.to_string()))?;
        self.writer
            .flush()
            .await
            .map_err(|e| McpError::Transport(e.to_string()))?;
        Ok(())
    }

    async fn read_response(&mut self) -> Result<JsonRpcResponse, McpError> {
        loop {
            let mut line = Vec::new();
            let n = self
                .reader
                .read_until(b'\n', &mut line)
                .await
                .map_err(|e| McpError::Transport(e.to_string()))?;
            if n == 0 {
                return Err(McpError::Transport("stdio server closed stdout".into()));
            }
            if let Some(resp) = jsonrpc::decode_response_line(&line) {
                return Ok(resp);
            }
        }
    }
}

pub struct StdioTransport {
    child: Child,
    framed: FramedClient<ChildStdout, ChildStdin>,
    _stderr: JoinHandle<()>,
}

impl StdioTransport {
    pub fn spawn(record: &McpServerRecord) -> Result<Self, McpError> {
        let command = record
            .command
            .as_deref()
            .filter(|c| !c.is_empty())
            .ok_or_else(|| McpError::Transport("stdio requires a command".into()))?;
        let mut cmd = Command::new(command);
        cmd.args(args_of(record));
        cmd.envs(env_of(record));
        if let Some(cwd) = record.cwd.as_deref().filter(|c| !c.is_empty()) {
            cmd.current_dir(cwd);
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = cmd
            .spawn()
            .map_err(|e| McpError::Transport(format!("spawn {command}: {e}")))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| McpError::Transport("no child stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| McpError::Transport("no child stdout".into()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| McpError::Transport("no child stderr".into()))?;
        Ok(Self {
            child,
            framed: FramedClient::new(stdout, stdin),
            _stderr: tokio::spawn(drain_stderr(stderr)),
        })
    }
}

#[async_trait]
impl McpTransport for StdioTransport {
    async fn request(&mut self, method: &str, params: Value) -> Result<Value, McpError> {
        self.framed.request(method, params).await
    }

    async fn notify(&mut self, method: &str, params: Value) -> Result<(), McpError> {
        self.framed.notify(method, params).await
    }

    async fn close(&mut self) -> Result<(), McpError> {
        let _ = self.child.start_kill();
        let _ = self.child.wait().await;
        Ok(())
    }
}

fn args_of(record: &McpServerRecord) -> Vec<String> {
    record
        .args
        .as_ref()
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

fn env_of(record: &McpServerRecord) -> Vec<(String, String)> {
    record
        .env
        .as_ref()
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(k, val)| val.as_str().map(|s| (k.clone(), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

async fn drain_stderr(mut err: ChildStderr) {
    let mut buf = [0u8; 4096];
    loop {
        match err.read(&mut buf).await {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
    }
}
