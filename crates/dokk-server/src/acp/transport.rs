//! ACP stdio transport: spawn the agent process and speak newline-delimited
//! JSON-RPC over stdin/stdout. stderr is drained in the background for
//! diagnostics only. argv is passed verbatim (no shell expansion).

use serde_json::Value;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, BufWriter};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

/// A running ACP agent process with a framed stdio channel.
pub struct AcpProcess {
    child: Child,
    stdin: BufWriter<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl AcpProcess {
    /// Spawn `command` with `args`, optionally in `cwd`.
    ///
    /// # Errors
    /// Returns an IO error when the process cannot be spawned.
    pub fn spawn(command: &str, args: &[String], cwd: Option<&str>) -> std::io::Result<Self> {
        let mut cmd = Command::new(command);
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(cwd) = cwd {
            cmd.current_dir(cwd);
        }
        let mut child = cmd.spawn()?;
        let stdin = BufWriter::new(
            child
                .stdin
                .take()
                .ok_or_else(|| std::io::Error::other("stdin pipe unavailable"))?,
        );
        let stdout = BufReader::new(
            child
                .stdout
                .take()
                .ok_or_else(|| std::io::Error::other("stdout pipe unavailable"))?,
        );

        // Drain stderr so a chatty agent cannot block on a full pipe.
        if let Some(stderr) = child.stderr.take() {
            tokio::spawn(async move {
                let mut reader = BufReader::new(stderr);
                let mut line = String::new();
                loop {
                    line.clear();
                    match reader.read_line(&mut line).await {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {}
                    }
                }
            });
        }

        Ok(Self {
            child,
            stdin,
            stdout,
        })
    }

    /// Send one JSON-RPC message (single line, no embedded newlines).
    ///
    /// # Errors
    /// Returns an IO error when the write or flush fails.
    pub async fn send(&mut self, msg: &Value) -> std::io::Result<()> {
        let mut line = serde_json::to_vec(msg)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        line.push(b'\n');
        self.stdin.write_all(&line).await?;
        self.stdin.flush().await
    }

    /// Read the next JSON-RPC message; `None` on EOF. Empty and non-JSON lines
    /// are skipped.
    ///
    /// # Errors
    /// Returns an IO error when reading stdout fails.
    pub async fn next_line(&mut self) -> std::io::Result<Option<Value>> {
        loop {
            let mut line = String::new();
            let read = self.stdout.read_line(&mut line).await?;
            if read == 0 {
                return Ok(None);
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
                return Ok(Some(value));
            }
        }
    }

    /// Read until a response matching `id` arrives (used for initialize and
    /// session setup, which have no interleaved notifications).
    ///
    /// # Errors
    /// Returns a string error when the agent closes early.
    pub async fn read_response(&mut self, id: u64) -> Result<Value, String> {
        loop {
            let Some(msg) = self.next_line().await.map_err(|e| e.to_string())? else {
                return Err("agent closed before responding".to_string());
            };
            if msg.get("id").and_then(Value::as_u64) == Some(id) {
                return Ok(msg);
            }
        }
    }

    /// Kill the child process and reap it.
    ///
    /// # Errors
    /// Returns an IO error when the child cannot be reaped.
    pub async fn kill(&mut self) -> std::io::Result<()> {
        let _ = self.child.start_kill();
        self.child.wait().await.map(|_| ())
    }
}
