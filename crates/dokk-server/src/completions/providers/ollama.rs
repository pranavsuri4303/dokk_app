//! Ollama provider: POST `{base_url}/api/chat` with NDJSON streaming
//! (`application/x-ndjson`). Each line is a JSON object with
//! `{message: {content: "..."}, done: false|true}`.
//! Configurable base URL via `DOKK_OLLAMA_BASE_URL` (default `http://localhost:11434`).

use async_trait::async_trait;
use futures::stream::BoxStream;
use futures::StreamExt;
use reqwest::Client;
use serde_json::Value;

use super::types::{Delta, ProviderError, ProviderModel, ProviderRequest, ToolCallDelta};
use super::Provider;

/// Ollama provider backed by a `reqwest` client.
pub struct OllamaProvider {
    client: Client,
    base_url: String,
}

impl OllamaProvider {
    /// Create a new Ollama provider.
    #[must_use]
    pub fn new(client: Client, base_url: String) -> Self {
        Self { client, base_url }
    }
}

#[async_trait]
impl Provider for OllamaProvider {
    fn id(&self) -> &'static str {
        "ollama"
    }

    async fn list_models(&self) -> Result<Vec<ProviderModel>, ProviderError> {
        let url = format!("{}/api/tags", self.base_url.trim_end_matches('/'));
        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| ProviderError::Upstream(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(ProviderError::Http {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }
        let body: Value = resp
            .json()
            .await
            .map_err(|e| ProviderError::InvalidResponse(e.to_string()))?;
        let models = body["models"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| {
                        Some(ProviderModel {
                            id: format!("ollama:{}", m["name"].as_str()?),
                            name: m["name"].as_str()?.to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(models)
    }

    async fn stream(
        &self,
        req: ProviderRequest,
    ) -> Result<BoxStream<'static, Result<Delta, ProviderError>>, ProviderError> {
        // Strip "ollama:" prefix from the model id for Ollama's API.
        let model = req
            .model
            .strip_prefix("ollama:")
            .unwrap_or(&req.model)
            .to_string();
        let url = format!("{}/api/chat", self.base_url.trim_end_matches('/'));
        let mut body = serde_json::json!({
            "model": model,
            "messages": req.messages.iter().map(|m| serde_json::json!({
                "role": m.role,
                "content": m.content,
            })).collect::<Vec<_>>(),
            "stream": true,
        });
        if !req.tools.is_empty() {
            let tools = req
                .tools
                .iter()
                .map(|t| {
                    serde_json::json!({
                        "type": "function",
                        "function": {
                            "name": t.name,
                            "description": t.description,
                            "parameters": t.parameters,
                        }
                    })
                })
                .collect::<Vec<_>>();
            body["tools"] = serde_json::json!(tools);
        }
        let resp = self
            .client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| ProviderError::Upstream(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(ProviderError::Http {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }
        let byte_stream = resp.bytes_stream();
        let stream = ndjson_lines(byte_stream)
            .filter_map(|line| async move {
                match line {
                    Ok(line) => parse_ollama_line(&line),
                    Err(e) => Some(Err(ProviderError::Upstream(e.to_string()))),
                }
            })
            .boxed();
        Ok(stream)
    }
}

fn parse_ollama_line(line: &str) -> Option<Result<Delta, ProviderError>> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let v: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return Some(Err(ProviderError::InvalidResponse(e.to_string()))),
    };
    let msg = &v["message"];
    let content = msg["content"].as_str().map(String::from);
    let role = msg["role"].as_str().map(String::from);
    let done = v["done"].as_bool().unwrap_or(false);
    if !done {
        if content.is_none() && role.is_none() {
            return None;
        }
        return Some(Ok(Delta {
            role,
            content,
            tool_calls: Vec::new(),
            finish_reason: None,
        }));
    }
    // Terminal frame — emit the finish reason (ignore trailing empty content).
    let finish_reason = if done { Some("stop".to_string()) } else { None };
    Some(Ok(Delta {
        role: None,
        content: None,
        tool_calls: parse_ollama_tool_calls(msg),
        finish_reason,
    }))
}

/// Parse Ollama's terminal `message.tool_calls` array into normalised deltas.
/// `arguments` is a JSON string or object depending on the model; objects are
/// serialised to a JSON string.
fn parse_ollama_tool_calls(msg: &Value) -> Vec<ToolCallDelta> {
    msg["tool_calls"]
        .as_array()
        .map(|calls| {
            calls
                .iter()
                .enumerate()
                .map(|(index, call)| {
                    let function = &call["function"];
                    let arguments = match &function["arguments"] {
                        Value::String(s) => Some(s.clone()),
                        Value::Null => None,
                        other => serde_json::to_string(other).ok(),
                    };
                    ToolCallDelta {
                        index,
                        id: None,
                        name: function["name"].as_str().map(String::from),
                        arguments,
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Decode a `reqwest` byte stream into NDJSON text lines.
fn ndjson_lines(
    stream: impl futures::Stream<Item = Result<bytes::Bytes, reqwest::Error>> + Send + Unpin + 'static,
) -> impl futures::Stream<Item = Result<String, reqwest::Error>> {
    struct State {
        buf: Vec<u8>,
    }
    Box::pin(futures::stream::unfold(
        (stream, State { buf: Vec::new() }),
        |(mut stream, mut state)| async move {
            loop {
                if let Some(pos) = state.buf.iter().position(|&b| b == b'\n') {
                    let line = state.buf.drain(..=pos).collect::<Vec<_>>();
                    let text = String::from_utf8_lossy(&line).into_owned();
                    return Some((Ok(text), (stream, state)));
                }
                match stream.next().await {
                    Some(Ok(chunk)) => state.buf.extend_from_slice(&chunk),
                    Some(Err(e)) => return Some((Err(e), (stream, state))),
                    None => {
                        if !state.buf.is_empty() {
                            let rest = std::mem::take(&mut state.buf);
                            let text = String::from_utf8_lossy(&rest).into_owned();
                            return Some((Ok(text), (stream, state)));
                        }
                        return None;
                    }
                }
            }
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ollama_delta() {
        let line =
            r#"{"model":"llama3","message":{"role":"assistant","content":"Hi"},"done":false}"#;
        let delta = parse_ollama_line(line).unwrap().unwrap();
        assert_eq!(delta.content.as_deref(), Some("Hi"));
        assert!(delta.finish_reason.is_none());
    }

    #[test]
    fn parse_ollama_finish() {
        let line = r#"{"model":"llama3","message":{"role":"assistant","content":""},"done":true}"#;
        let delta = parse_ollama_line(line).unwrap().unwrap();
        assert_eq!(delta.finish_reason.as_deref(), Some("stop"));
    }

    #[test]
    fn parse_ollama_empty_line() {
        assert!(parse_ollama_line("").is_none());
    }

    #[test]
    fn parse_ollama_done_tool_calls() {
        let line = r#"{"model":"llama3","message":{"role":"assistant","content":"","tool_calls":[{"function":{"name":"get_weather","arguments":"{\"city\":\"Paris\"}"}},{"function":{"name":"get_time","arguments":{"tz":"UTC"}}}]},"done":true}"#;
        let delta = parse_ollama_line(line).unwrap().unwrap();
        assert_eq!(delta.finish_reason.as_deref(), Some("stop"));
        assert_eq!(delta.tool_calls.len(), 2);

        let first = &delta.tool_calls[0];
        assert_eq!(first.index, 0);
        assert!(first.id.is_none());
        assert_eq!(first.name.as_deref(), Some("get_weather"));
        assert_eq!(first.arguments.as_deref(), Some("{\"city\":\"Paris\"}"));

        let second = &delta.tool_calls[1];
        assert_eq!(second.index, 1);
        assert!(second.id.is_none());
        assert_eq!(second.name.as_deref(), Some("get_time"));
        assert_eq!(second.arguments.as_deref(), Some("{\"tz\":\"UTC\"}"));
    }
}
