use crate::auth::SessionTokens;
use crate::completions::sse_parser::*;
use crate::completions::stream::*;
use crate::completions::types::*;
use crate::mock::MockTransport;
use crate::transport::HttpMethod;
use futures::StreamExt as _;
use serde_json::json;
use std::sync::Arc;

fn session_auth() -> crate::auth::AuthSource {
    crate::auth::AuthSource::Session(SessionTokens {
        session_id: "session-real".into(),
        access_token: "token".into(),
        refresh_token: None,
        expires_at_unix_ms: i64::MAX,
        refresh_expires_at_unix_ms: i64::MAX,
    })
}

/// A synthetic socket.io connection id (shaped like an engine.io `sid`,
/// not a UUID — it is not the PKCE auth-session id).
const SOCKET_SID: &str = "sid-xK9pQ2mN7vR4tL8w";

#[test]
fn completion_request_wire_field_names_are_snake_case() {
    let req = CompletionRequest::agentic(
        "qwen3.8-flash",
        vec![ChatMessage::new(Role::User, "hi")],
        "chat-uuid",
        "request-uuid",
        Some(SOCKET_SID.into()),
    );
    let v = req.to_value().unwrap();
    // rule 3: these exact names MUST be present.
    assert_eq!(v["chat_id"], "chat-uuid");
    assert_eq!(v["id"], "request-uuid");
    assert_eq!(v["session_id"], SOCKET_SID);
    assert_eq!(v["stream"], true);
    assert_eq!(v["model"], "qwen3.8-flash");
    assert_eq!(v["messages"][0]["role"], "user");
    assert_eq!(v["messages"][0]["content"], "hi");
    // and no camelCase impostors
    assert!(v.get("chatId").is_none());
    assert!(v.get("sessionId").is_none());
}

#[test]
fn absent_socket_sid_is_omitted_not_fabricated() {
    let req = CompletionRequest::agentic(
        "qwen3.8-flash",
        vec![ChatMessage::new(Role::User, "hi")],
        "chat-uuid",
        "request-uuid",
        None,
    );
    let v = req.to_value().unwrap();
    // Vendor: `session_id: undefined` → key absent. Never null, never "",
    // never a synthesized UUID/placeholder.
    assert!(
        v.get("session_id").is_none(),
        "session_id must be omitted when no socket.io sid exists: {v}"
    );
    assert!(!v.to_string().contains("session_id"));
    // Rule 3 quad minus the unavailable sid still serialized; stream hard-forced.
    assert_eq!(v["chat_id"], "chat-uuid");
    assert_eq!(v["id"], "request-uuid");
    assert_eq!(v["stream"], true);
    // `req.session_id` itself stays None — nothing was back-filled.
    assert!(req.session_id.is_none());
}

#[test]
fn caller_supplied_socket_sid_is_preserved_on_the_struct() {
    let req = CompletionRequest::agentic("m", vec![], "c", "i", Some(SOCKET_SID.into()));
    assert_eq!(req.session_id.as_deref(), Some(SOCKET_SID));
    // Verbatim, including an engine.io-style value that is not a UUID.
    assert_eq!(
        serde_json::to_value(&req).unwrap()["session_id"],
        SOCKET_SID
    );
}

#[test]
fn stream_false_is_serialized_as_true() {
    let mut req = CompletionRequest::agentic(
        "m",
        vec![ChatMessage::new(Role::User, "hi")],
        "c",
        "i",
        None,
    );
    req.stream = false;
    assert_eq!(req.to_value().unwrap()["stream"], true);
    let direct = serde_json::to_value(&req).unwrap();
    assert_eq!(direct["stream"], true);
}

#[test]
fn parse_sse_lines_handles_multi_chunk_fixture() {
    let buf = concat!(
        ": keep-alive comment\n",
        "\n",
        "data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"role\":\"assistant\",\"content\":\"Hel\"}}]}\n",
        "\n",
        "data: {\"id\":\"c1\",\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}\n",
        "\n",
        "data: {\"id\":\"c1\",\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n",
        "\n",
        "data: [DONE]\n",
        "\n",
    );
    let items = parse_sse_lines(buf);
    assert_eq!(items.len(), 4);
    assert_eq!(items[0].clone().chunk_text(), "Hel");
    assert_eq!(items[1].clone().chunk_text(), "lo");
    assert!(matches!(&items[2], SseItem::Chunk(c) if c.is_finished()));
    assert_eq!(items[3], SseItem::Done);
}

#[test]
fn parser_buffers_partial_lines_and_split_json() {
    let mut p = SseParser::new();
    assert_eq!(p.push("data: {\"id\":\"x\",\"choi"), Vec::new());
    assert_eq!(p.push("ces\":[{\"delta\":{\"content\":\"par"), Vec::new());
    let items = p.push("tial\"}}]}\n");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].clone().chunk_text(), "partial");
    // newline-less tail only flushes on finish
    assert_eq!(p.push("data: [DONE]"), Vec::new());
    let tail = p.finish();
    assert_eq!(tail, vec![SseItem::Done]);
}

#[test]
fn malformed_data_line_surfaces_without_killing_parse() {
    let items = parse_sse_lines("data: not json\n");
    assert_eq!(items, vec![SseItem::Malformed("not json".into())]);
}

#[test]
fn chunk_delta_text_concatenates_choices() {
    let chunk: ChatChunk = serde_json::from_value(json!({
        "id": "c", "choices": [
            {"delta": {"content": "a"}},
            {"delta": {"content": "b"}}
        ]
    }))
    .unwrap();
    assert_eq!(chunk.delta_text(), "ab");
    assert!(!chunk.is_finished());
}

#[test]
fn transport_request_targets_completions_path() {
    let req = CompletionRequest::agentic("m", vec![], "c", "i", None);
    let t = req
        .transport_request(crate::auth::AuthSource::Anonymous)
        .unwrap();
    assert_eq!(t.method, HttpMethod::Post);
    assert_eq!(t.path, COMPLETIONS_PATH);
}

// ── new-chat wire shape tests ───────────────────────────────────────────

#[test]
fn agentic_new_chat_serializes_parent_id_null_and_omits_chat_id() {
    let req = CompletionRequest::agentic_new_chat(
        "qwen3.8-flash",
        vec![ChatMessage::new(Role::User, "hello")],
        "request-uuid",
        Some(SOCKET_SID.into()),
    );
    let v = req.to_value().unwrap();
    // New-chat path: parent_id is null, chat_id is absent.
    assert_eq!(v["parent_id"], serde_json::Value::Null);
    assert!(
        v.get("chat_id").is_none(),
        "chat_id must be absent for new chat"
    );
    // Fields that are always present:
    assert_eq!(v["model"], "qwen3.8-flash");
    assert_eq!(v["id"], "request-uuid");
    assert_eq!(v["session_id"], SOCKET_SID);
    assert_eq!(v["stream"], true);
    assert_eq!(v["messages"][0]["role"], "user");
    assert_eq!(v["messages"][0]["content"], "hello");
    // No camelCase impostors.
    assert!(v.get("chatId").is_none());
    assert!(v.get("parentId").is_none());
}

#[test]
fn agentic_new_chat_without_socket_sid_omits_both_session_id_and_chat_id() {
    let req = CompletionRequest::agentic_new_chat(
        "m",
        vec![ChatMessage::new(Role::User, "hi")],
        "request-uuid",
        None,
    );
    let v = req.to_value().unwrap();
    assert_eq!(v["parent_id"], serde_json::Value::Null);
    assert!(v.get("chat_id").is_none());
    assert!(v.get("session_id").is_none());
    assert!(!v.to_string().contains("session_id"));
    assert!(!v.to_string().contains("chat_id"));
    assert_eq!(v["id"], "request-uuid");
    assert_eq!(v["stream"], true);
}

#[test]
fn agentic_new_chat_preserves_id_and_stream_invariants() {
    let req = CompletionRequest::agentic_new_chat(
        "m",
        vec![ChatMessage::new(Role::User, "hi")],
        "req-id",
        None,
    );
    let v = req.to_value().unwrap();
    // id is always present for the assistant message node.
    assert_eq!(v["id"], "req-id");
    // stream is always true regardless of struct field value.
    assert_eq!(v["stream"], true);
    // parent_id is null for new chat.
    assert_eq!(v["parent_id"], serde_json::Value::Null);
}

#[test]
fn agentic_existing_chat_quad_unchanged_by_new_chat_addition() {
    // The existing agentic() constructor must still produce the exact
    // wire shape it always did: chat_id present, no parent_id.
    let req = CompletionRequest::agentic(
        "qwen3.8-flash",
        vec![ChatMessage::new(Role::User, "hi")],
        "chat-uuid",
        "request-uuid",
        Some(SOCKET_SID.into()),
    );
    let v = req.to_value().unwrap();
    assert_eq!(v["chat_id"], "chat-uuid");
    assert_eq!(v["id"], "request-uuid");
    assert_eq!(v["session_id"], SOCKET_SID);
    assert_eq!(v["stream"], true);
    // parent_id must be absent — existing chat path never sends it.
    assert!(
        v.get("parent_id").is_none(),
        "parent_id must be absent for existing chats"
    );
    assert!(!v.to_string().contains("parent_id"));
}

#[test]
fn agentic_new_chat_transport_request_targets_completions_path() {
    let req = CompletionRequest::agentic_new_chat("m", vec![], "i", None);
    let t = req
        .transport_request(crate::auth::AuthSource::Anonymous)
        .unwrap();
    assert_eq!(t.method, HttpMethod::Post);
    assert_eq!(t.path, COMPLETIONS_PATH);
}

/// Scripted chunked-stream mock (A20): one SSE chunk carrying `[DONE]`
/// plus a trailing chunk that must never be polled.
fn done_stream_mock() -> Arc<MockTransport> {
    let mock = Arc::new(MockTransport::new());
    mock.canned_stream(
        HttpMethod::Post,
        COMPLETIONS_PATH,
        200,
        vec![
            b"data: {\"choices\":[{\"delta\":{\"content\":\"done\"}}]}\n\ndata: [DONE]\n\n"
                .to_vec(),
            b"data: {\"choices\":[{\"delta\":{\"content\":\"after-done\"}}]}\n\n".to_vec(),
        ],
    );
    mock
}

#[tokio::test]
async fn done_terminates_stream_without_further_transport_poll() {
    let mock = done_stream_mock();
    let req = CompletionRequest::agentic(
        "m",
        vec![ChatMessage::new(Role::User, "hi")],
        "chat-1",
        "req-1",
        Some(SOCKET_SID.into()),
    );
    let items: Vec<SseItem> = stream_sse_with(mock.clone(), session_auth(), req)
        .filter_map(|r| async move { r.ok() })
        .collect()
        .await;
    assert_eq!(items.len(), 2, "chunk + Done only: {items:?}");
    assert_eq!(items[0].clone().chunk_text(), "done");
    assert_eq!(items[1], SseItem::Done);
    assert_eq!(mock.call_count(), 1);
    assert_eq!(
        mock.stream_polls(),
        1,
        "transport must not be polled again after [DONE]"
    );
}

#[tokio::test]
async fn agentic_new_chat_stream_terminates_on_done() {
    let mock = done_stream_mock();
    let req = CompletionRequest::agentic_new_chat(
        "m",
        vec![ChatMessage::new(Role::User, "hi")],
        "req-1",
        None,
    );
    let items: Vec<SseItem> = stream_sse_with(mock.clone(), session_auth(), req)
        .filter_map(|r| async move { r.ok() })
        .collect()
        .await;
    assert_eq!(items.len(), 2, "chunk + Done only: {items:?}");
    assert_eq!(items[0].clone().chunk_text(), "done");
    assert_eq!(items[1], SseItem::Done);
    assert_eq!(mock.call_count(), 1);
    assert_eq!(
        mock.stream_polls(),
        1,
        "transport must not be polled again after [DONE]"
    );
    // Verify new-chat wire shape on the recorded body.
    let (_, body) = mock.last_body().unwrap();
    let body = body.unwrap();
    assert_eq!(body["parent_id"], serde_json::Value::Null);
    assert!(body.get("chat_id").is_none());
    assert_eq!(body["id"], "req-1");
    assert_eq!(body["stream"], true);
}

/// One-shot streaming mock whose single chunk completes the stream.
fn ok_stream_mock() -> Arc<MockTransport> {
    let mock = Arc::new(MockTransport::new());
    mock.canned_stream(
        HttpMethod::Post,
        COMPLETIONS_PATH,
        200,
        vec![
            b"data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\ndata: [DONE]\n\n".to_vec(),
        ],
    );
    mock
}

#[tokio::test]
async fn completion_stream_passes_caller_socket_sid_verbatim() {
    let mock = ok_stream_mock();
    let req = CompletionRequest::agentic(
        "m",
        vec![ChatMessage::new(Role::User, "hi")],
        "chat-1",
        "req-1",
        Some(SOCKET_SID.into()),
    );
    let text: String = stream_sse(mock.clone(), session_auth(), req)
        .map(|r| r.unwrap().delta_text())
        .collect::<Vec<_>>()
        .await
        .concat();
    assert_eq!(text, "ok");
    let (_, body) = mock.last_body().unwrap();
    let body = body.unwrap();
    // The caller's socket.io sid reaches the wire untouched. In
    // particular it is NOT replaced by the credentials'
    // PKCE auth-session id ("session-real").
    assert_eq!(body["session_id"], SOCKET_SID);
    assert_ne!(body["session_id"], "session-real");
    assert_eq!(body["chat_id"], "chat-1");
    assert_eq!(body["id"], "req-1");
    assert_eq!(body["stream"], true);
}

#[tokio::test]
async fn completion_stream_without_socket_sid_omits_session_id() {
    let mock = ok_stream_mock();
    let req = CompletionRequest::agentic(
        "m",
        vec![ChatMessage::new(Role::User, "hi")],
        "chat-1",
        "req-1",
        None,
    );
    let text: String = stream_sse(mock.clone(), session_auth(), req)
        .map(|r| r.unwrap().delta_text())
        .collect::<Vec<_>>()
        .await
        .concat();
    assert_eq!(text, "ok");
    let (_, body) = mock.last_body().unwrap();
    let body = body.unwrap();
    // No sid yet (Lane 1.1): the key is absent — the PKCE auth-session id
    // is NOT smuggled in as a stand-in.
    assert!(body.get("session_id").is_none(), "{body}");
    assert_eq!(body["chat_id"], "chat-1");
    assert_eq!(body["id"], "req-1");
    assert_eq!(body["stream"], true);
}

#[tokio::test]
async fn chunk_boundaries_splitting_utf8_and_json_decode_cleanly() {
    let mock = Arc::new(MockTransport::new());
    // "🚀" = F0 9F 9A 80 and "é" = C3 A9 are each split across chunk
    // boundaries; the JSON token `content` is split as well.
    mock.canned_stream(
        HttpMethod::Post,
        COMPLETIONS_PATH,
        200,
        vec![
            b"data: {\"choices\":[{\"delta\":{\"cont".to_vec(),
            b"ent\":\"\xF0\x9F".to_vec(),
            b"\x9A\x80\xC3".to_vec(),
            b"\xA9\"}}]}\n\ndata: [DONE]\n\n".to_vec(),
        ],
    );
    let req = CompletionRequest::agentic("m", vec![], "c", "i", None);
    let text: String = stream_sse(mock.clone(), session_auth(), req)
        .map(|r| r.unwrap().delta_text())
        .collect::<Vec<_>>()
        .await
        .concat();
    assert_eq!(text, "🚀é");
    assert_eq!(mock.stream_polls(), 4);
}

#[tokio::test]
async fn api_key_and_anonymous_never_reach_transport() {
    for auth in [
        crate::auth::AuthSource::ApiKey("sk-test".into()),
        crate::auth::AuthSource::Anonymous,
    ] {
        let mock = Arc::new(MockTransport::new());
        mock.canned_stream(
            HttpMethod::Post,
            COMPLETIONS_PATH,
            200,
            vec![b"data: [DONE]\n\n".to_vec()],
        );
        let req = CompletionRequest::agentic(
            "m",
            vec![ChatMessage::new(Role::User, "hi")],
            "chat-1",
            "req-1",
            // Even with a sid, an API-key/anonymous credential never
            // reaches the transport (rule 2).
            Some(SOCKET_SID.into()),
        );
        let items: Vec<Result<SseItem, crate::error::DokkClientError>> =
            stream_sse_with(mock.clone(), auth, req).collect().await;
        assert_eq!(items.len(), 1);
        match &items[0] {
            Err(crate::error::DokkClientError::NotConfigured(msg)) => {
                assert!(
                    msg.contains("PKCE session required — run dokk login"),
                    "{msg}"
                );
            }
            other => panic!("expected NotConfigured, got {other:?}"),
        }
        assert_eq!(mock.call_count(), 0);
    }
}

#[tokio::test]
async fn session_with_empty_session_id_is_rejected() {
    let mock = Arc::new(MockTransport::new());
    let auth = crate::auth::AuthSource::Session(SessionTokens {
        session_id: String::new(),
        access_token: "t".into(),
        refresh_token: None,
        expires_at_unix_ms: i64::MAX,
        refresh_expires_at_unix_ms: i64::MAX,
    });
    let req = CompletionRequest::agentic("m", vec![], "c", "i", None);
    let items: Vec<_> = stream_sse_with(mock.clone(), auth, req).collect().await;
    assert!(matches!(
        items.as_slice(),
        [Err(crate::error::DokkClientError::NotConfigured(_))]
    ));
    assert_eq!(mock.call_count(), 0);
}

impl SseItem {
    fn chunk_text(self) -> String {
        match self {
            Self::Chunk(c) => c.delta_text(),
            other => panic!("expected chunk, got {other:?}"),
        }
    }
}
