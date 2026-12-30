//! ACP (Agent Client Protocol) JSON-RPC helpers: requests, responses, and
//! `session/update` parsing. Protocol authority: agentclientprotocol.com (v2).

use serde_json::Value;

/// Build a client → agent JSON-RPC request.
#[must_use]
pub fn request(id: u64, method: &str, params: Value) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("jsonrpc".to_string(), Value::String("2.0".to_string()));
    map.insert("id".to_string(), Value::from(id));
    map.insert("method".to_string(), Value::String(method.to_string()));
    map.insert("params".to_string(), params);
    Value::Object(map)
}

/// Build a response to an agent → client request (echoes the request id).
#[must_use]
pub fn response(id: &Value, result: Value) -> Value {
    let mut map = serde_json::Map::new();
    map.insert("jsonrpc".to_string(), Value::String("2.0".to_string()));
    map.insert("id".to_string(), id.clone());
    map.insert("result".to_string(), result);
    Value::Object(map)
}

/// The `session/update` variants Dokk forwards to the UI / event log.
#[derive(Debug)]
pub enum SessionUpdate {
    MessageChunk {
        text: String,
    },
    ToolCall {
        call_id: String,
        title: Option<String>,
        name: Option<String>,
        kind: Option<String>,
        status: Option<String>,
        raw_input: Option<Value>,
    },
    ToolContent {
        call_id: String,
        text: String,
    },
    State {
        state: Option<String>,
        stop_reason: Option<String>,
    },
    Ignored,
}

/// Parse one `session/update` notification into a [`SessionUpdate`].
#[must_use]
pub fn parse_update(msg: &Value) -> SessionUpdate {
    let update = &msg["params"]["update"];
    match update["sessionUpdate"].as_str().unwrap_or("") {
        "agent_message_chunk" => SessionUpdate::MessageChunk {
            text: update["content"]["text"].as_str().unwrap_or("").to_string(),
        },
        "tool_call_update" => SessionUpdate::ToolCall {
            call_id: update["toolCallId"].as_str().unwrap_or("").to_string(),
            title: update["title"].as_str().map(String::from),
            name: update["name"].as_str().map(String::from),
            kind: update["kind"].as_str().map(String::from),
            status: update["status"].as_str().map(String::from),
            raw_input: update.get("rawInput").cloned(),
        },
        "tool_call_content_chunk" => SessionUpdate::ToolContent {
            call_id: update["toolCallId"].as_str().unwrap_or("").to_string(),
            text: update["content"]["content"]["text"]
                .as_str()
                .unwrap_or("")
                .to_string(),
        },
        "state_update" => SessionUpdate::State {
            state: update["state"].as_str().map(String::from),
            stop_reason: update["stopReason"].as_str().map(String::from),
        },
        _ => SessionUpdate::Ignored,
    }
}

/// Fields of a `session/request_permission` request that matter to Dokk.
pub struct PermissionRequest {
    pub id: Value,
    pub title: String,
    pub command: String,
    pub tool_call_id: Option<String>,
    /// `subject.type` ("command" | "`tool_call`" | …).
    pub subject_type: String,
    /// `subject.toolCall.kind` (edit | delete | move | execute | …).
    pub tool_kind: Option<String>,
    /// (optionId, kind) pairs as offered by the agent.
    pub options: Vec<(String, String)>,
}

/// Parse a `session/request_permission` request; `None` when malformed.
#[must_use]
pub fn parse_permission(msg: &Value) -> Option<PermissionRequest> {
    let params = &msg["params"];
    let subject = &params["subject"];
    let title = params["title"].as_str().unwrap_or("command").to_string();
    let command = subject["command"]
        .as_str()
        .map_or_else(|| title.clone(), String::from);
    let tool_call_id = subject["toolCallId"].as_str().map(String::from);
    let subject_type = subject["type"].as_str().unwrap_or("command").to_string();
    let tool_kind = subject["toolCall"]["kind"].as_str().map(String::from);
    let options = params["options"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|o| {
                    let id = o["optionId"].as_str()?.to_string();
                    let kind = o["kind"].as_str().unwrap_or("").to_string();
                    Some((id, kind))
                })
                .collect()
        })
        .unwrap_or_default();
    Some(PermissionRequest {
        id: msg["id"].clone(),
        title,
        command,
        tool_call_id,
        subject_type,
        tool_kind,
        options,
    })
}

/// Find the agent's option id for a permission kind (`allow_once`, `reject_once`).
#[must_use]
pub fn option_id_for(options: &[(String, String)], kind: &str) -> Option<String> {
    options
        .iter()
        .find(|(_, k)| k == kind)
        .map(|(id, _)| id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_message_chunk_and_state() {
        let update = json!({
            "method": "session/update",
            "params": { "sessionId": "s", "update": {
                "sessionUpdate": "agent_message_chunk",
                "messageId": "m_1",
                "content": { "type": "text", "text": "hi" }
            }}
        });
        match parse_update(&update) {
            SessionUpdate::MessageChunk { text } => assert_eq!(text, "hi"),
            other => panic!("unexpected update: {other:?}"),
        }

        let state = json!({
            "method": "session/update",
            "params": { "sessionId": "s", "update": {
                "sessionUpdate": "state_update", "state": "idle", "stopReason": "end_turn"
            }}
        });
        match parse_update(&state) {
            SessionUpdate::State { state, stop_reason } => {
                assert_eq!(state.as_deref(), Some("idle"));
                assert_eq!(stop_reason.as_deref(), Some("end_turn"));
            }
            other => panic!("unexpected update: {other:?}"),
        }
    }

    #[test]
    fn parses_tool_call_update() {
        let msg = json!({
            "method": "session/update",
            "params": { "sessionId": "s", "update": {
                "sessionUpdate": "tool_call_update",
                "toolCallId": "call_1",
                "title": "Run tests",
                "kind": "execute",
                "status": "pending",
                "rawInput": { "command": "cargo test" }
            }}
        });
        match parse_update(&msg) {
            SessionUpdate::ToolCall {
                call_id,
                title,
                status,
                ..
            } => {
                assert_eq!(call_id, "call_1");
                assert_eq!(title.as_deref(), Some("Run tests"));
                assert_eq!(status.as_deref(), Some("pending"));
            }
            other => panic!("unexpected update: {other:?}"),
        }
    }

    #[test]
    fn parses_permission_request_and_options() {
        let msg = json!({
            "jsonrpc": "2.0", "id": 7, "method": "session/request_permission",
            "params": {
                "sessionId": "s",
                "title": "Run tests?",
                "subject": { "type": "command", "command": "cargo test", "toolCallId": "call_1" },
                "options": [
                    { "optionId": "allow-once", "name": "Allow once", "kind": "allow_once" },
                    { "optionId": "reject-once", "name": "Reject", "kind": "reject_once" }
                ]
            }
        });
        let req = parse_permission(&msg).expect("parses");
        assert_eq!(req.command, "cargo test");
        assert_eq!(req.tool_call_id.as_deref(), Some("call_1"));
        assert_eq!(
            option_id_for(&req.options, "allow_once").as_deref(),
            Some("allow-once")
        );
        assert_eq!(
            option_id_for(&req.options, "reject_once").as_deref(),
            Some("reject-once")
        );
    }
}
