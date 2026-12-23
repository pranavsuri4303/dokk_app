//! Direct local Ollama fallback client (`http://localhost:11434`).
//!
//! Used when the Dokk server is unreachable and the user has Ollama running
//! locally, so chat keeps working fully offline. Built on `reqwest` 0.13 with
//! `rustls` only (the 0.12 `rustls-tls` feature was renamed `rustls`) and
//! `futures` streams — no `tokio-util` needed: the NDJSON stream is parsed
//! with a small manual line-buffering state machine so the per-line parser
//! stays a pure, unit-testable function ([`parse_ndjson_line`]).
//!
//! Nothing in this module requires a running Ollama to compile or test; the
//! tests speak NDJSON fixtures through the pure parser and probe a dead
//! loopback port for the unavailability path.

use std::collections::VecDeque;
use std::time::Duration;

use futures::{Stream, StreamExt};
use serde::{Deserialize, Serialize};

use crate::error::LocalError;

/// Default local Ollama endpoint.
pub const DEFAULT_BASE_URL: &str = "http://localhost:11434";

/// Timeout used for liveness probes ([`OllamaClient::available`]).
const AVAILABILITY_TIMEOUT: Duration = Duration::from_millis(1_500);

/// A single local Ollama model as reported by `GET /api/tags`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OllamaModel {
    /// Model tag, e.g. `"llama3.2:3b"`.
    pub name: String,
    /// Size on disk in bytes, when the server reports it.
    pub size_bytes: Option<i64>,
    /// Architecture family (e.g. `"llama"`), when the server reports it and
    /// it is non-empty.
    pub family: Option<String>,
}

/// One chat turn sent to `POST /api/chat`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OllamaChatMessage {
    /// `"system"`, `"user"`, or `"assistant"`.
    pub role: String,
    /// Message text.
    pub content: String,
}

impl OllamaChatMessage {
    /// Construct a message from anything convertible into `String`.
    pub fn new(role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
        }
    }
}

/// One streamed assistant delta from `POST /api/chat` (NDJSON).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OllamaChunk {
    /// Role reported for this delta (usually `"assistant"`; defaults to
    /// `"assistant"` when the terminal `done` event omits the message).
    pub role: String,
    /// Delta text; empty on the final `done` event.
    pub content: String,
    /// `true` on the terminal event of the stream.
    pub done: bool,
}

/// Minimal async client for a local Ollama server.
#[derive(Debug, Clone)]
pub struct OllamaClient {
    base_url: String,
    http: reqwest::Client,
}

impl OllamaClient {
    /// Client pointed at [`DEFAULT_BASE_URL`].
    #[must_use]
    pub fn new() -> Self {
        Self::with_base_url(DEFAULT_BASE_URL)
    }

    /// Client pointed at a custom base URL (scheme + host + port; a trailing
    /// slash is trimmed).
    #[must_use]
    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_owned(),
            http: reqwest::Client::new(),
        }
    }

    /// The base URL this client talks to.
    #[must_use]
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Cheap liveness probe: `GET /api/version` with a short timeout.
    /// Never errors — a non-responding server is simply *not* available.
    pub async fn available(&self) -> bool {
        let url = format!("{}/api/version", self.base_url);
        match self
            .http
            .get(url)
            .timeout(AVAILABILITY_TIMEOUT)
            .send()
            .await
        {
            Ok(resp) => resp.status().is_success(),
            Err(_) => false,
        }
    }

    /// List installed models via `GET /api/tags`.
    ///
    /// # Errors
    ///
    /// [`LocalError::Http`] on transport failure, a non-2xx status, or a
    /// malformed response body.
    pub async fn list_models(&self) -> Result<Vec<OllamaModel>, LocalError> {
        let url = format!("{}/api/tags", self.base_url);
        let resp = self.http.get(url).send().await.map_err(LocalError::http)?;
        let status = resp.status();
        if !status.is_success() {
            return Err(LocalError::Http {
                status: Some(u16::from(status)),
                message: format!("GET /api/tags failed: {status}"),
            });
        }
        let body: TagsResponse = resp.json().await.map_err(LocalError::http)?;
        Ok(body
            .models
            .into_iter()
            .map(|m| OllamaModel {
                name: m.name,
                size_bytes: m.size,
                family: m.details.map(|d| d.family).filter(|f| !f.is_empty()),
            })
            .collect())
    }

    /// Stream a chat completion from `POST /api/chat` as NDJSON chunks.
    ///
    /// The returned stream yields [`OllamaChunk`]s; a chunk with `done: true`
    /// is the last item. Transport/protocol failures surface as
    /// `Err(LocalError)` items *inside* the stream, after which it terminates.
    ///
    /// # Errors
    ///
    /// [`LocalError::Http`] if the request fails outright or the server
    /// answers with a non-2xx status (before the stream is created).
    pub async fn chat_stream(
        &self,
        model: &str,
        messages: Vec<OllamaChatMessage>,
    ) -> Result<impl Stream<Item = Result<OllamaChunk, LocalError>> + Send, LocalError> {
        let url = format!("{}/api/chat", self.base_url);
        let body = serde_json::json!({
            "model": model,
            "messages": messages,
            "stream": true,
        });
        let resp = self
            .http
            .post(url)
            .json(&body)
            .send()
            .await
            .map_err(LocalError::http)?;
        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(LocalError::Http {
                status: Some(u16::from(status)),
                message: format!("POST /api/chat failed: {status}: {text}"),
            });
        }

        let byte_stream = resp.bytes_stream();
        // Manual NDJSON line buffering state:
        // (transport, in-progress line bytes, parsed-but-not-yet-yielded).
        let state = (byte_stream, Vec::<u8>::new(), VecDeque::new());
        Ok(futures::stream::unfold(
            state,
            move |mut state| async move {
                loop {
                    if let Some(item) = state.2.pop_front() {
                        return Some((item, state));
                    }
                    match state.0.next().await {
                        None => {
                            // End of body: flush a trailing line without newline.
                            if state.1.iter().any(|b| !b.is_ascii_whitespace()) {
                                let line = std::mem::take(&mut state.1);
                                if let Some(parsed) = parse_ndjson_line(&line) {
                                    state.2.push_back(parsed);
                                }
                                continue;
                            }
                            return None;
                        }
                        Some(Err(err)) => {
                            return Some((Err(LocalError::http(err)), state));
                        }
                        Some(Ok(bytes)) => {
                            state.1.extend_from_slice(&bytes);
                            while let Some(pos) = state.1.iter().position(|&b| b == b'\n') {
                                let mut line: Vec<u8> = state.1.drain(..=pos).collect();
                                line.pop(); // drop '\n'
                                            // Strip a trailing '\r' for CRLF tolerance.
                                let line = line.strip_suffix(b"\r").unwrap_or(&line);
                                if let Some(parsed) = parse_ndjson_line(line) {
                                    state.2.push_back(parsed);
                                }
                            }
                        }
                    }
                }
            },
        ))
    }
}

impl Default for OllamaClient {
    fn default() -> Self {
        Self::new()
    }
}

/// Parse one NDJSON line from `/api/chat` into an [`OllamaChunk`].
///
/// Blank lines yield `None`; parse failures yield
/// `Some(Err(LocalError::Ollama(..)))`. This is the pure, tested seam of
/// [`OllamaClient::chat_stream`].
pub fn parse_ndjson_line(line: &[u8]) -> Option<Result<OllamaChunk, LocalError>> {
    if line.iter().all(u8::is_ascii_whitespace) {
        return None;
    }
    let parsed: StreamLine = match serde_json::from_slice(line) {
        Ok(v) => v,
        Err(err) => return Some(Err(LocalError::ollama(err))),
    };
    let message = parsed.message;
    Some(Ok(OllamaChunk {
        role: message
            .as_ref()
            .map_or_else(|| "assistant".to_owned(), |m| m.role.clone()),
        content: message.map_or_else(String::new, |m| m.content),
        done: parsed.done,
    }))
}

#[derive(Deserialize)]
struct StreamLine {
    message: Option<StreamMessage>,
    #[serde(default)]
    done: bool,
}

#[derive(Deserialize)]
struct StreamMessage {
    #[serde(default)]
    role: String,
    #[serde(default)]
    content: String,
}

#[derive(Deserialize)]
struct TagsResponse {
    #[serde(default)]
    models: Vec<TagModel>,
}

#[derive(Deserialize)]
struct TagModel {
    name: String,
    #[serde(default)]
    size: Option<i64>,
    #[serde(default)]
    details: Option<TagDetails>,
}

#[derive(Deserialize)]
struct TagDetails {
    #[serde(default)]
    family: String,
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn parses_multiple_ndjson_lines_purely() {
        let lines = [
            br#"{"model":"llama3.2","created_at":"2026-01-01T00:00:00Z","message":{"role":"assistant","content":"Hel"},"done":false}"#.as_slice(),
            br#"{"model":"llama3.2","created_at":"2026-01-01T00:00:00Z","message":{"role":"assistant","content":"lo"},"done":false}"#.as_slice(),
            br#"{"model":"llama3.2","created_at":"2026-01-01T00:01:00Z","message":{"role":"assistant","content":""},"done":true,"total_duration":123}"#.as_slice(),
        ];
        let chunks: Vec<OllamaChunk> = lines
            .iter()
            .map(|l| parse_ndjson_line(l).expect("line").expect("valid"))
            .collect();
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].content, "Hel");
        assert!(!chunks[0].done);
        assert_eq!(chunks[1].content, "lo");
        assert_eq!(chunks[2].content, "");
        assert!(chunks[2].done);
        assert_eq!(chunks[0].role, "assistant");
    }

    #[test]
    fn blank_lines_are_skipped() {
        assert!(parse_ndjson_line(b"").is_none());
        assert!(parse_ndjson_line(b"  \t ").is_none());
    }

    #[test]
    fn done_line_without_message_defaults() {
        let line = br#"{"model":"llama3.2","done":true}"#;
        let chunk = parse_ndjson_line(line).expect("line").expect("valid");
        assert!(chunk.done);
        assert_eq!(chunk.role, "assistant");
        assert_eq!(chunk.content, "");
    }

    #[test]
    fn malformed_line_is_an_error() {
        let chunk = parse_ndjson_line(b"{not json");
        assert!(matches!(chunk, Some(Err(LocalError::Ollama(_)))));
    }

    #[test]
    fn base_url_trims_trailing_slash() {
        let client = OllamaClient::with_base_url("http://127.0.0.1:9999/");
        assert_eq!(client.base_url(), "http://127.0.0.1:9999");
    }

    #[tokio::test]
    async fn available_is_false_for_dead_port() {
        // Bind-then-drop a loopback listener so the port is almost certainly
        // dead (connection refused, not a hang). No Ollama required.
        let addr = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
            l.local_addr().expect("addr")
        };
        let client = OllamaClient::with_base_url(format!("http://{addr}"));
        assert!(!client.available().await);
    }
}
