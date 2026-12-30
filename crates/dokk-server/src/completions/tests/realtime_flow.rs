//! Flow tests: streamed completions emit vendor-contract realtime events
//! through `RealtimeHandle` (`docs/api/domains/realtime.json`).

use std::sync::Arc;

use axum::http::StatusCode;
use futures::stream::BoxStream;
use futures::StreamExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

use crate::auth::flow_tests::{bearer_req, body_json, signin, signup};
use crate::completions::providers::{
    Delta, Provider, ProviderError, ProviderModel, ProviderRequest,
};
use crate::infra::realtime_mocks::{RecordedSend, SendTarget};
use crate::store::RealtimeHandle;

use super::{seed_model, test_app_with, TestApp};

async fn app_token_and_user(mut deltas: Vec<Delta>) -> (TestApp, String, Uuid) {
    deltas.insert(
        0,
        Delta {
            role: Some("assistant".into()),
            ..Delta::default()
        },
    );
    let provider: Arc<dyn Provider> = Arc::new(super::MockCompletionProvider { deltas });
    let t = test_app_with(provider);
    seed_model(&t.models).await;
    signup(&t.app, "realtime-flow@test.local").await;
    let (_, body, _) = signin(&t.app, "realtime-flow@test.local", "testpass123").await;
    (
        t,
        body["token"].as_str().unwrap().to_string(),
        Uuid::parse_str(body["id"].as_str().unwrap()).unwrap(),
    )
}

fn completion_body(
    assistant_id: Uuid,
    chat_id: Option<&str>,
    session_id: Option<&str>,
    stream: bool,
) -> Value {
    let mut body = json!({
        "model": "test-model",
        "messages": [{"role": "user", "content": "hello"}],
        "id": assistant_id.to_string(),
        "stream": stream,
    });
    if let Some(chat_id) = chat_id {
        body["chat_id"] = json!(chat_id);
    } else {
        body["parent_id"] = Value::Null;
    }
    if let Some(sid) = session_id {
        body["session_id"] = json!(sid);
    }
    body
}

async fn send(t: &TestApp, token: &str, body: Value) -> String {
    let req = bearer_req("POST", "/api/chat/completions", token, Some(body));
    let resp = t.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn chat_sends(sends: &[RecordedSend]) -> Vec<&RecordedSend> {
    sends
        .iter()
        .filter(|s| matches!(s.target, SendTarget::Chat { .. }))
        .collect()
}

fn user_sends(sends: &[RecordedSend], user_id: Uuid) -> Vec<&RecordedSend> {
    sends
        .iter()
        .filter(|s| s.target == SendTarget::User(user_id))
        .collect()
}

fn chat_target(send: &RecordedSend) -> (&str, Option<&str>) {
    match &send.target {
        SendTarget::Chat { chat_id, skip_sid } => (chat_id.as_str(), skip_sid.as_deref()),
        other => panic!("expected chat target, got {other:?}"),
    }
}

#[tokio::test]
async fn streamed_completion_emits_turn_deltas_and_done() {
    let (t, token, user_id) = app_token_and_user(vec![
        Delta::content("Hello"),
        Delta::content(" world"),
        Delta::finish("stop"),
    ])
    .await;
    let assistant_id = Uuid::now_v7();
    let sse = send(&t, &token, completion_body(assistant_id, None, None, true)).await;
    assert!(sse.contains("Hello") && sse.contains("data: [DONE]"));
    let sends = t.realtime.sends();
    let chats = chat_sends(&sends);
    let users = user_sends(&sends, user_id);
    assert_eq!(chats.len(), 4, "turn + 2 deltas + done");
    assert_eq!(users.len(), 3, "2 deltas + done");

    let (chat_id, skip_sid) = chat_target(chats[0]);
    assert_eq!(skip_sid, None);
    assert_eq!(chats[0].event, "events");
    assert_eq!(chats[0].payload["message_id"], assistant_id.to_string());
    assert_eq!(chats[0].payload["user_id"], user_id.to_string());
    assert_eq!(chats[0].payload["shared"], true);
    assert_eq!(chats[0].payload["data"]["type"], "chat:messages");
    let turn = &chats[0].payload["data"]["data"];
    assert_eq!(turn["currentId"], assistant_id.to_string());
    let messages = turn["messages"].as_object().unwrap();
    assert_eq!(messages.len(), 2);
    let assistant = messages.get(assistant_id.to_string().as_str()).unwrap();
    assert_eq!(assistant["role"], "assistant");
    assert_eq!(assistant["model"], "test-model");
    assert_eq!(assistant["done"], false);
    let (user_msg_id, user_msg) = messages
        .iter()
        .find(|(k, _)| k.as_str() != assistant_id.to_string())
        .unwrap();
    assert_eq!(user_msg["role"], "user");
    assert_eq!(user_msg["content"], "hello");
    assert_eq!(user_msg["parentId"], Value::Null);
    assert_eq!(user_msg["childrenIds"], json!([assistant_id.to_string()]));
    assert_eq!(user_msg["done"], true);
    assert_eq!(assistant["parentId"], user_msg_id.as_str());

    for (i, (text, seq)) in [("Hello", 1), (" world", 2)].into_iter().enumerate() {
        let direct = users[i];
        assert!(direct.payload.get("shared").is_none());
        assert!(direct.payload.get("internal").is_none());
        assert_eq!(direct.payload["data"]["type"], "response:completion");
        let inner = &direct.payload["data"]["data"];
        assert_eq!(inner["type"], "response.output_text.delta");
        assert_eq!(inner["item_id"], assistant_id.to_string());
        assert_eq!(inner["output_index"], 0);
        assert_eq!(inner["content_index"], 0);
        assert_eq!(inner["delta"], text);
        assert_eq!(inner["sequence"], seq);
        let shared = chats[1 + i];
        assert_eq!(shared.payload["shared"], true);
        assert_eq!(shared.payload["user_id"], user_id.to_string());
        assert_eq!(shared.payload["data"]["data"]["sequence"], seq);
        assert_eq!(shared.payload["data"]["data"]["delta"], text);
    }
    assert_eq!(chat_target(chats[1]).0, chat_id);

    let done = users[2].payload["data"]["data"].clone();
    assert_eq!(users[2].payload["data"]["type"], "chat:completion");
    assert_eq!(done["done"], true);
    assert_eq!(done["title"], "hello");
    assert!(done.get("usage").is_none());
    assert!(done.get("sequence").is_none());
    let item = &done["output"][0];
    assert_eq!(item["type"], "message");
    assert_eq!(item["id"], assistant_id.to_string());
    assert_eq!(item["status"], "completed");
    assert_eq!(item["role"], "assistant");
    assert_eq!(item["content"][0]["type"], "output_text");
    assert_eq!(item["content"][0]["text"], "Hello world");

    let shared_done = &chats[3].payload["data"]["data"];
    assert_eq!(shared_done["done"], true);
    assert!(shared_done.get("title").is_none(), "title is not shared");
    assert_eq!(
        shared_done["output"][0]["content"][0]["text"],
        "Hello world"
    );
    assert_eq!(
        t.realtime.next_sequence(chat_id, &assistant_id.to_string()),
        1
    );
}

#[tokio::test]
async fn session_id_is_passed_as_skip_sid() {
    let (t, token, user_id) =
        app_token_and_user(vec![Delta::content("hi"), Delta::finish("stop")]).await;
    let assistant_id = Uuid::now_v7();
    let sid = "sid-requester-123";
    let body = completion_body(assistant_id, None, Some(sid), true);
    let sse = send(&t, &token, body).await;
    assert!(sse.contains("data: [DONE]"));

    let sends = t.realtime.sends();
    let chats = chat_sends(&sends);
    assert_eq!(chats.len(), 3, "turn + delta + done");
    for send in &chats {
        let (_, skip_sid) = chat_target(send);
        assert_eq!(
            skip_sid,
            Some(sid),
            "shared copy skips the requester socket"
        );
    }
    assert_eq!(
        user_sends(&sends, user_id).len(),
        2,
        "delta + done to user room"
    );
}

#[tokio::test]
async fn no_session_id_omits_skip_sid() {
    let (t, token, _user) =
        app_token_and_user(vec![Delta::content("hi"), Delta::finish("stop")]).await;
    let body = completion_body(Uuid::now_v7(), None, None, true);
    send(&t, &token, body).await;
    let sends = t.realtime.sends();
    let chats = chat_sends(&sends);
    assert_eq!(chats.len(), 3);
    for send in &chats {
        let (_, skip_sid) = chat_target(send);
        assert_eq!(skip_sid, None, "no session_id must not fabricate skip_sid");
    }
}

#[tokio::test]
async fn existing_chat_completion_emits_with_chat_id_and_title() {
    let (t, token, user_id) =
        app_token_and_user(vec![Delta::content("reply"), Delta::finish("stop")]).await;
    let req = bearer_req(
        "POST",
        "/api/v1/chats/new",
        &token,
        Some(json!({"chat": {"title": "Existing"}})),
    );
    let resp = t.app.clone().oneshot(req).await.unwrap();
    let chat_id = body_json(resp).await["id"].as_str().unwrap().to_string();

    let assistant_id = Uuid::now_v7();
    let body = completion_body(assistant_id, Some(&chat_id), Some("sid-9"), true);
    send(&t, &token, body).await;

    let sends = t.realtime.sends();
    for send in &sends {
        assert_eq!(send.payload["chat_id"], chat_id.as_str());
        assert_eq!(send.payload["message_id"], assistant_id.to_string());
    }
    let done = user_sends(&sends, user_id)[1].payload["data"]["data"].clone();
    assert_eq!(done["done"], true);
    assert_eq!(done["title"], "Existing");
    assert_eq!(done["output"][0]["content"][0]["text"], "reply");
    // Completion must preserve the chat title it reports.
    let req = bearer_req("GET", &format!("/api/v1/chats/{chat_id}"), &token, None);
    let resp = t.app.clone().oneshot(req).await.unwrap();
    assert_eq!(body_json(resp).await["title"], "Existing");
}

#[tokio::test]
async fn non_streaming_completion_emits_turn_and_done_without_deltas() {
    let (t, token, user_id) =
        app_token_and_user(vec![Delta::content("full reply"), Delta::finish("stop")]).await;
    let assistant_id = Uuid::now_v7();
    let req = bearer_req(
        "POST",
        "/api/chat/completions",
        &token,
        Some(completion_body(assistant_id, None, None, false)),
    );
    let resp = t.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(body["object"], "chat.completion");

    let sends = t.realtime.sends();
    assert_eq!(chat_sends(&sends).len(), 2, "turn + done");
    let users = user_sends(&sends, user_id);
    assert_eq!(users.len(), 1, "done only — no streamed deltas");
    assert_eq!(users[0].payload["data"]["type"], "chat:completion");
    assert_eq!(users[0].payload["data"]["data"]["done"], true);
    assert_eq!(
        users[0].payload["data"]["data"]["output"][0]["content"][0]["text"],
        "full reply"
    );
    assert_eq!(sends[0].payload["data"]["type"], "chat:messages");
}

struct FailingStreamProvider;

#[async_trait::async_trait]
impl Provider for FailingStreamProvider {
    fn id(&self) -> &'static str {
        "failing"
    }

    async fn list_models(&self) -> Result<Vec<ProviderModel>, ProviderError> {
        Ok(vec![])
    }

    async fn stream(
        &self,
        _req: ProviderRequest,
    ) -> Result<BoxStream<'static, Result<Delta, ProviderError>>, ProviderError> {
        let items: Vec<Result<Delta, ProviderError>> = vec![
            Ok(Delta::content("part")),
            Err(ProviderError::Upstream("boom".into())),
        ];
        Ok(futures::stream::iter(items).boxed())
    }
}

#[tokio::test]
async fn mid_stream_error_emits_chat_message_error() {
    let t = test_app_with(Arc::new(FailingStreamProvider));
    seed_model(&t.models).await;
    signup(&t.app, "realtime-error@test.local").await;
    let (_, body, _) = signin(&t.app, "realtime-error@test.local", "testpass123").await;
    let token = body["token"].as_str().unwrap().to_string();
    let user_id = Uuid::parse_str(body["id"].as_str().unwrap()).unwrap();

    let assistant_id = Uuid::now_v7();
    send(&t, &token, completion_body(assistant_id, None, None, true)).await;

    let sends = t.realtime.sends();
    let error = sends
        .iter()
        .find(|s| s.payload["data"]["type"] == "chat:message:error")
        .expect("stream error emits chat:message:error");
    assert_eq!(
        error.payload["data"]["data"]["error"]["content"]
            .as_str()
            .unwrap(),
        "upstream error: boom"
    );
    let users = user_sends(&sends, user_id);
    assert_eq!(
        users.last().unwrap().payload["data"]["type"],
        "chat:completion"
    );
    assert_eq!(users.last().unwrap().payload["data"]["data"]["done"], true);
}

#[tokio::test]
async fn new_chat_derives_default_title_and_sse_carries_chat_id() {
    let (t, token, user_id) =
        app_token_and_user(vec![Delta::content("reply"), Delta::finish("stop")]).await;
    let assistant_id = Uuid::now_v7();
    let sse = send(&t, &token, completion_body(assistant_id, None, None, true)).await;

    // SSE frames carry the server-assigned chat_id and the derived title.
    assert!(sse.contains("\"chat_id\""));
    assert!(sse.contains("\"title\":\"hello\""));
    assert!(sse.contains("data: [DONE]"));

    let sends = t.realtime.sends();
    let user_events = user_sends(&sends, user_id);
    let done = user_events
        .iter()
        .find(|s| s.payload["data"]["type"] == "chat:completion")
        .expect("done event to user room");
    assert_eq!(done.payload["data"]["data"]["done"], true);
    assert_eq!(done.payload["data"]["data"]["title"], "hello");
    let chat_id = done.payload["chat_id"].as_str().unwrap();
    assert_ne!(chat_id, "");

    // The chat is persisted with the derived title.
    let req = bearer_req("GET", &format!("/api/v1/chats/{chat_id}"), &token, None);
    let resp = t.app.clone().oneshot(req).await.unwrap();
    assert_eq!(body_json(resp).await["title"], "hello");
}
