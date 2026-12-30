//! Session event-log HTTP flow tests (mock stores; no network).
#![allow(missing_docs, clippy::assert_is_empty, clippy::too_many_lines)]

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::auth::flow_tests::{api_key, bearer_req, body_json, harness, send, Harness};
use crate::store::EventLogStore;

async fn create_chat_id(h: &Harness, key: &str) -> String {
    let resp = send(
        &h.app,
        bearer_req(
            "POST",
            "/api/v1/chats/new",
            key,
            Some(json!({"chat": {"title": "Events"}})),
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    body_json(resp).await["id"].as_str().unwrap().to_string()
}

async fn seed_events(h: &Harness, session_id: Uuid) {
    for (kind, payload) in [
        (
            "tool/call",
            json!({"calls": [{"id": "c1", "name": "mcp__fs__read", "arguments": "{}"}]}),
        ),
        (
            "tool/result",
            json!({"call_id": "c1", "content": {"text": "ok"}}),
        ),
    ] {
        h.session_events
            .append_event(session_id, kind, payload)
            .await
            .unwrap();
    }
}

fn seqs(value: &Value) -> Vec<i64> {
    value["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["seq"].as_i64().unwrap())
        .collect()
}

#[tokio::test]
async fn http_session_events_read_path_returns_owner_events_and_curses() {
    let h = harness();
    let owner = Uuid::now_v7();
    let key = api_key(&h, owner).await;
    let chat = create_chat_id(&h, &key).await;
    let session_id = Uuid::parse_str(&chat).unwrap();
    seed_events(&h, session_id).await;

    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/sessions/{chat}/events"),
            &key,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(seqs(&body), vec![0, 1]);
    assert_eq!(body["nextSeq"], 1);
    assert_eq!(body["events"][0]["kind"], "tool/call");
    assert_eq!(body["events"][0]["sessionId"], chat.as_str());
    assert_eq!(
        body["events"][0]["payload"]["calls"][0]["name"],
        "mcp__fs__read"
    );
    assert!(body["events"][0]["createdAt"].as_str().is_some());
    assert_eq!(body["events"][1]["kind"], "tool/result");

    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/sessions/{chat}/events?after_seq=0"),
            &key,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(seqs(&body), vec![1]);
    assert_eq!(body["nextSeq"], 1);

    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/sessions/{chat}/events?after_seq=1"),
            &key,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert!(seqs(&body).is_empty());
    assert_eq!(body["nextSeq"], 1);
}

#[tokio::test]
async fn http_session_events_requires_auth_ownership_and_valid_cursor() {
    let h = harness();
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    let owner_key = api_key(&h, owner).await;
    let other_key = api_key(&h, other).await;
    let chat = create_chat_id(&h, &owner_key).await;
    let session_id = Uuid::parse_str(&chat).unwrap();
    seed_events(&h, session_id).await;

    let negative = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/sessions/{chat}/events?after_seq=-1"),
            &owner_key,
            None,
        ),
    )
    .await;
    assert_eq!(negative.status(), StatusCode::BAD_REQUEST);

    let foreign = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/sessions/{chat}/events"),
            &other_key,
            None,
        ),
    )
    .await;
    assert_eq!(foreign.status(), StatusCode::NOT_FOUND);

    let unknown = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/sessions/{}/events", Uuid::now_v7()),
            &owner_key,
            None,
        ),
    )
    .await;
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);

    let anonymous = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/sessions/{chat}/events"))
        .body(Body::empty())
        .unwrap();
    let anonymous = send(&h.app, anonymous).await;
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
}
