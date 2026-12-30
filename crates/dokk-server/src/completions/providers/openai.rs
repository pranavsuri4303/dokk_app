//! OpenAI-compatible provider: POST `{base_url}/chat/completions` with
//! SSE (`text/event-stream`) response. Configurable base URL + bearer key
//! via env vars `DOKK_OPENAI_BASE_URL` / `DOKK_OPENAI_API_KEY`.
//! x-source: `OpenAI` chat completions API (SSE variant).

use async_trait::async_trait;
use futures::stream::BoxStream;
use futures::StreamExt;
use reqwest::Client;
use serde_json::Value;

use super::types::{Delta, ProviderError, ProviderModel, ProviderRequest, ToolCallDelta};
use super::Provider;

/// OpenAI-compatible provider backed by a `reqwest` client.
pub struct OpenAiProvider {
    client: Client,
    base_url: String,
    api_key: String,
}

impl OpenAiProvider {
    /// Create a new OpenAI-compatible provider.
    #[must_use]
    pub fn new(client: Client, base_url: String, api_key: String) -> Self {
        Self {
            client,
            base_url,
            api_key,
        }
    }

    /// Attach the bearer token only when a key is configured; keyless local
    /// OpenAI-compatible servers (LM Studio, llama.cpp, vLLM) are valid.
    fn with_auth(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        if self.api_key.is_empty() {
            req
        } else {
            req.bearer_auth(&self.api_key)
        }
    }
}

#[async_trait]
impl Provider for OpenAiProvider {
    fn id(&self) -> &'static str {
        "openai"
    }

    async fn list_models(&self) -> Result<Vec<ProviderModel>, ProviderError> {
        let url = format!("{}/models", self.base_url.trim_end_matches('/'));
        let resp = self
            .with_auth(self.client.get(&url))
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
        let models = body["data"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| {
                        Some(ProviderModel {
                            id: m["id"].as_str()?.to_string(),
                            name: m["id"].as_str()?.to_string(),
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
        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));
        let mut body = serde_json::json!({
            "model": req.model,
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
        if let Some(tool_choice) = &req.tool_choice {
            body["tool_choice"] = serde_json::json!(tool_choice);
        }
        let resp = self
            .with_auth(self.client.post(&url))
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
        let stream = sse_lines(byte_stream)
            .filter_map(|line| async move {
                match line {
                    Ok(line) => {
                        let line = line.trim();
                        if line.is_empty() {
                            return None;
                        }
                        let payload = line
                            .strip_prefix("data: ")
                            .or_else(|| line.strip_prefix("data:"))
                            .unwrap_or(line)
                            .trim();
                        if payload == "[DONE]" {
                            return None;
                        }
                        if payload.is_empty() {
                            return None;
                        }
                        parse_openai_chunk(payload)
                    }
                    Err(e) => Some(Err(ProviderError::Upstream(e.to_string()))),
                }
            })
            .boxed();
        Ok(stream)
    }
}

fn parse_openai_chunk(payload: &str) -> Option<Result<Delta, ProviderError>> {
    let v: Value = match serde_json::from_str(payload) {
        Ok(v) => v,
        Err(e) => return Some(Err(ProviderError::InvalidResponse(e.to_string()))),
    };
    let choices = v["choices"].as_array()?;
    let choice = choices.first()?;
    let delta = &choice["delta"];
    let finish_reason = choice["finish_reason"].as_str().map(String::from);
    if delta.is_null() && finish_reason.is_none() {
        return None;
    }
    let tool_calls = delta["tool_calls"]
        .as_array()
        .map(|calls| {
            calls
                .iter()
                .enumerate()
                .map(|(position, call)| {
                    let function = &call["function"];
                    ToolCallDelta {
                        index: call["index"]
                            .as_u64()
                            .and_then(|i| usize::try_from(i).ok())
                            .unwrap_or(position),
                        id: call["id"].as_str().map(String::from),
                        name: function["name"].as_str().map(String::from),
                        arguments: function["arguments"].as_str().map(String::from),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    Some(Ok(Delta {
        role: delta["role"].as_str().map(String::from),
        content: delta["content"].as_str().map(String::from),
        tool_calls,
        finish_reason,
    }))
}

/// Decode a `reqwest` byte stream into SSE text lines.
fn sse_lines(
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
    fn parse_openai_chunk_delta() {
        let json = r#"{"id":"chatcmpl-1","choices":[{"index":0,"delta":{"role":"assistant","content":"Hello"},"finish_reason":null}]}"#;
        let delta = parse_openai_chunk(json).unwrap().unwrap();
        assert_eq!(delta.role.as_deref(), Some("assistant"));
        assert_eq!(delta.content.as_deref(), Some("Hello"));
        assert!(delta.finish_reason.is_none());
    }

    #[test]
    fn parse_openai_chunk_finish() {
        let json =
            r#"{"id":"chatcmpl-1","choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}"#;
        let delta = parse_openai_chunk(json).unwrap().unwrap();
        assert_eq!(delta.finish_reason.as_deref(), Some("stop"));
    }

    #[test]
    fn parse_openai_chunk_empty() {
        assert!(parse_openai_chunk(r#"{"choices":[]}"#).is_none());
    }

    #[test]
    fn parse_openai_chunk_tool_call() {
        let json = r#"{"id":"chatcmpl-1","choices":[{"index":0,"delta":{"role":"assistant","content":null,"tool_calls":[{"index":0,"id":"call_abc","type":"function","function":{"name":"get_weather","arguments":"{\"city\":"}}]},"finish_reason":null}]}"#;
        let delta = parse_openai_chunk(json).unwrap().unwrap();
        assert_eq!(delta.role.as_deref(), Some("assistant"));
        assert!(delta.content.is_none());
        assert_eq!(delta.tool_calls.len(), 1);
        let call = &delta.tool_calls[0];
        assert_eq!(call.index, 0);
        assert_eq!(call.id.as_deref(), Some("call_abc"));
        assert_eq!(call.name.as_deref(), Some("get_weather"));
        assert_eq!(call.arguments.as_deref(), Some("{\"city\":"));
    }

    #[test]
    fn parse_openai_chunk_tool_call_arguments_continuation() {
        let json = r#"{"id":"chatcmpl-1","choices":[{"index":0,"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"Paris\"}"}}]},"finish_reason":null}]}"#;
        let delta = parse_openai_chunk(json).unwrap().unwrap();
        assert_eq!(delta.tool_calls.len(), 1);
        let call = &delta.tool_calls[0];
        assert_eq!(call.index, 0);
        assert!(call.id.is_none());
        assert!(call.name.is_none());
        assert_eq!(call.arguments.as_deref(), Some("\"Paris\"}"));
    }
}
