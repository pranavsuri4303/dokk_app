//! End-to-end tests of the `socketioxide` layer: HTTP long-polling frames driven
//! through the mounted axum router (no live socket.io client needed).

use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use serde_json::{json, Value};
use tower::ServiceExt;

use super::test_support::TestRealtime;
use super::{build_socket_io, SocketMount};
use crate::store::realtime::RealtimeHandle;

const POLL_WAIT: Duration = Duration::from_millis(400);
const QUIET_WAIT: Duration = Duration::from_millis(60);
const NO_PACKET_WAIT: Duration = Duration::from_millis(120);

fn app_for(rt: &TestRealtime) -> (Router, std::sync::Arc<dyn RealtimeHandle>) {
    let SocketMount { layer, handle } = build_socket_io(rt.ctx.clone());
    let app: Router = Router::new().layer(layer);
    (app, handle)
}

async fn request(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<String>,
) -> (StatusCode, String) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .body(body.map_or_else(Body::empty, Body::from))
        .expect("request");
    let resp = app.clone().oneshot(req).await.expect("infallible");
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 2 * 1024 * 1024)
        .await
        .expect("body");
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

struct PollClient {
    app: Router,
    sid: String,
}

impl PollClient {
    async fn open(app: &Router) -> Self {
        let (status, body) = request(
            app,
            Method::GET,
            "/ws/socket.io/?EIO=4&transport=polling",
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let json_part = body.strip_prefix('0').unwrap_or(&body);
        let open: Value = serde_json::from_str(json_part).expect("open packet");
        Self {
            app: app.clone(),
            sid: open["sid"].as_str().expect("sid").to_string(),
        }
    }

    fn uri(&self) -> String {
        format!("/ws/socket.io/?EIO=4&transport=polling&sid={}", self.sid)
    }

    async fn post(&self, packet: &str) -> StatusCode {
        let uri = self.uri();
        let (status, body) = request(&self.app, Method::POST, &uri, Some(packet.to_string())).await;
        assert_eq!(body, "ok", "engine.io POST ack body");
        status
    }

    async fn poll(&self, wait: Duration) -> Vec<String> {
        let uri = self.uri();
        let fut = request(&self.app, Method::GET, &uri, None);
        match tokio::time::timeout(wait, fut).await {
            Ok((status, body)) => {
                assert_eq!(status, StatusCode::OK, "{body}");
                body.split('\u{1e}')
                    .filter(|packet| !packet.is_empty())
                    .map(str::to_string)
                    .collect()
            }
            Err(_) => Vec::new(),
        }
    }

    /// Poll until the first packets arrive, then keep draining briefly so frames
    /// queued by follow-up awaits in the same handler are collected too.
    async fn collect(&self, first_wait: Duration, quiet: Duration) -> Vec<String> {
        let mut out = Vec::new();
        let mut wait = first_wait;
        loop {
            let packets = self.poll(wait).await;
            if packets.is_empty() {
                break;
            }
            out.extend(packets);
            wait = quiet;
        }
        out
    }

    async fn emit(&self, ack_id: i64, event: &str, payload: &Value) {
        let packet = format!("42{ack_id}{}", json!([event, payload]));
        assert_eq!(self.post(&packet).await, StatusCode::OK);
    }
}

/// Connect over polling; returns the socket sid or the CONNECT_ERROR message.
async fn connect(app: &Router, token: &str) -> Result<(PollClient, String), String> {
    let client = PollClient::open(app).await;
    let auth = json!({ "token": token });
    assert_eq!(client.post(&format!("40{auth}")).await, StatusCode::OK);
    for packet in client.poll(POLL_WAIT).await {
        if let Some(rest) = packet.strip_prefix("40") {
            let ack: Value = serde_json::from_str(rest).expect("connect ack");
            return Ok((client, ack["sid"].as_str().expect("socket sid").to_string()));
        }
        if let Some(rest) = packet.strip_prefix("44") {
            let error: Value = serde_json::from_str(rest).expect("connect_error");
            return Err(error["message"].as_str().unwrap_or_default().to_string());
        }
    }
    panic!("no CONNECT / CONNECT_ERROR packet");
}

fn event_frames(packets: &[String]) -> Vec<(String, Value)> {
    packets
        .iter()
        .filter_map(|packet| {
            let rest = packet.strip_prefix("42")?;
            let args: Vec<Value> = serde_json::from_str(rest).ok()?;
            let name = args.first()?.as_str()?.to_string();
            Some((name, args.get(1).cloned().unwrap_or(Value::Null)))
        })
        .collect()
}

fn ack_frames(packets: &[String]) -> Vec<(i64, Value)> {
    packets
        .iter()
        .filter_map(|packet| {
            let rest = packet.strip_prefix("43")?;
            let digits = rest.find(|c: char| !c.is_ascii_digit())?;
            let id: i64 = rest[..digits].parse().ok()?;
            let args: Vec<Value> = serde_json::from_str(&rest[digits..]).ok()?;
            Some((id, args.first().cloned().unwrap_or(Value::Null)))
        })
        .collect()
}

#[tokio::test]
async fn connect_with_valid_token_joins_user_room_and_receives_events() {
    let rt = TestRealtime::new();
    let (user, _, token) = rt.add_session("Ada").await;
    let (app, handle) = app_for(&rt);

    let (client, socket_sid) = connect(&app, &token).await.expect("connect");
    assert_ne!(socket_sid, "");

    handle
        .send_to_user(user, "events", json!({"data": {"type": "access:updated"}}))
        .await
        .unwrap();
    let packets = client.collect(POLL_WAIT, QUIET_WAIT).await;
    let events = event_frames(&packets);
    assert_eq!(events.len(), 1, "{packets:?}");
    assert_eq!(events[0].0, "events");
    assert_eq!(events[0].1, json!({"data": {"type": "access:updated"}}));
}

#[tokio::test]
async fn connect_rejects_api_keys_and_bad_tokens() {
    let rt = TestRealtime::new();
    let (_, _, token) = rt.add_session("Ada").await;
    let (app, _) = app_for(&rt);

    let err = connect(&app, "sk-0123456789abcdef")
        .await
        .err()
        .expect("api key rejected");
    assert!(err.contains("API keys"), "{err}");
    let err = connect(&app, "not-a-jwt")
        .await
        .err()
        .expect("bad token rejected");
    assert!(err.contains("invalid") || err.contains("expired"), "{err}");
    let err = connect(&app, "")
        .await
        .err()
        .expect("missing token rejected");
    assert!(err.contains("authentication required"), "{err}");

    assert!(
        connect(&app, &token).await.is_ok(),
        "valid token still connects"
    );
}

#[tokio::test]
async fn user_join_rotates_token_identity_in_place() {
    let rt = TestRealtime::new();
    let (user, _, token1) = rt.add_session("Ada").await;
    let token2 = rt.add_token(user).await;
    let (app, _) = app_for(&rt);

    let (client, _) = connect(&app, &token1).await.expect("connect");
    let payload = json!({"auth": {"token": token2}});
    client.emit(1, "user-join", &payload).await;
    let packets = client.collect(POLL_WAIT, QUIET_WAIT).await;
    let acks = ack_frames(&packets);
    assert_eq!(
        acks,
        vec![(1, json!({"id": user.to_string(), "name": "Ada"}))],
        "{packets:?}"
    );
}

#[tokio::test]
async fn user_join_for_another_user_disconnects_socket() {
    let rt = TestRealtime::new();
    let (_, _, token1) = rt.add_session("Ada").await;
    let (_, _, token_b) = rt.add_session("Zed").await;
    let (app, _) = app_for(&rt);

    let (client, _) = connect(&app, &token1).await.expect("connect");
    let payload = json!({"auth": {"token": token_b}});
    client.emit(1, "user-join", &payload).await;
    let packets = client.collect(POLL_WAIT, QUIET_WAIT).await;
    assert_eq!(ack_frames(&packets), Vec::new(), "{packets:?}");
    assert!(packets.iter().any(|packet| packet == "41"), "{packets:?}");
}

#[tokio::test]
async fn events_chat_join_acks_presence_and_routes_room_broadcasts() {
    let rt = TestRealtime::new();
    let (user, _, token) = rt.add_session("Ada").await;
    let chat_id = rt.add_chat(user).await.to_string();
    let (app, handle) = app_for(&rt);
    let (client, socket_sid) = connect(&app, &token).await.expect("connect");

    let join = json!({"chat_id": chat_id, "data": {"type": "join"}});
    client.emit(1, "events:chat", &join).await;
    let packets = client.collect(POLL_WAIT, QUIET_WAIT).await;
    assert_eq!(ack_frames(&packets), vec![(1, json!(true))], "{packets:?}");
    let events = event_frames(&packets);
    assert_eq!(events.len(), 1, "{packets:?}");
    assert_eq!(
        events[0].1,
        json!({
            "chat_id": chat_id,
            "shared": true,
            "data": {
                "type": "chat:presence",
                "data": {"users": [{"id": user.to_string(), "name": "Ada"}]},
            },
        })
    );

    let payload = json!({"chat_id": chat_id, "message_id": "m1", "data": {"type": "status"}});
    handle
        .send_to_chat(&chat_id, "events", payload.clone(), Some(&socket_sid))
        .await
        .unwrap();
    let skipped = client.poll(NO_PACKET_WAIT).await;
    assert_eq!(
        event_frames(&skipped),
        Vec::new(),
        "skip_sid excludes requester"
    );

    handle
        .send_to_chat(&chat_id, "events", payload.clone(), None)
        .await
        .unwrap();
    let delivered = client.collect(POLL_WAIT, QUIET_WAIT).await;
    let events = event_frames(&delivered);
    assert_eq!(
        events,
        vec![("events".to_string(), payload)],
        "{delivered:?}"
    );

    client.emit(2, "events:chat", &join).await;
    let packets = client.collect(POLL_WAIT, QUIET_WAIT).await;
    assert_eq!(ack_frames(&packets), vec![(2, json!(true))], "{packets:?}");
}

#[tokio::test]
async fn events_chat_join_denied_for_other_users_chat() {
    let rt = TestRealtime::new();
    let (owner, _, owner_token) = rt.add_session("Owner").await;
    let chat_id = rt.add_chat(owner).await.to_string();
    let (_, _, other_token) = rt.add_session("Other").await;
    let (app, handle) = app_for(&rt);

    let (other, _) = connect(&app, &other_token).await.expect("connect");
    let join = json!({"chat_id": chat_id, "data": {"type": "join"}});
    other.emit(1, "events:chat", &join).await;
    let packets = other.collect(POLL_WAIT, QUIET_WAIT).await;
    assert_eq!(ack_frames(&packets), vec![(1, json!(false))], "{packets:?}");
    assert_eq!(event_frames(&packets), Vec::new(), "{packets:?}");

    handle
        .send_to_chat(&chat_id, "events", json!({"secret": true}), None)
        .await
        .unwrap();
    assert_eq!(event_frames(&other.poll(NO_PACKET_WAIT).await), Vec::new());

    // Invalid/non-saved chat ids also ack false (`socket/main.py:1099-1103`).
    let bad = json!({"chat_id": "temporary:abc", "data": {"type": "join"}});
    other.emit(2, "events:chat", &bad).await;
    let packets = other.collect(POLL_WAIT, QUIET_WAIT).await;
    assert_eq!(ack_frames(&packets), vec![(2, json!(false))], "{packets:?}");

    // The owner still joins the same room.
    let _ = connect(&app, &owner_token).await.expect("owner connect");
}

#[tokio::test]
async fn events_chat_leave_acks_and_stops_delivery() {
    let rt = TestRealtime::new();
    let (user, _, token) = rt.add_session("Ada").await;
    let chat_id = rt.add_chat(user).await.to_string();
    let (app, handle) = app_for(&rt);
    let (client, _) = connect(&app, &token).await.expect("connect");

    let join = json!({"chat_id": chat_id, "data": {"type": "join"}});
    client.emit(1, "events:chat", &join).await;
    let joined = client.collect(POLL_WAIT, QUIET_WAIT).await;
    assert_eq!(ack_frames(&joined), vec![(1, json!(true))], "{joined:?}");

    let leave = json!({"chat_id": chat_id, "data": {"type": "leave"}});
    client.emit(2, "events:chat", &leave).await;
    let packets = client.collect(POLL_WAIT, QUIET_WAIT).await;
    assert_eq!(ack_frames(&packets), vec![(2, json!(true))], "{packets:?}");
    assert_eq!(event_frames(&packets), Vec::new(), "{packets:?}");

    handle
        .send_to_chat(&chat_id, "events", json!({"nope": true}), None)
        .await
        .unwrap();
    assert_eq!(event_frames(&client.poll(NO_PACKET_WAIT).await), Vec::new());

    client.emit(3, "events:chat", &leave).await;
    let packets = client.collect(POLL_WAIT, QUIET_WAIT).await;
    assert_eq!(ack_frames(&packets), vec![(3, json!(false))], "{packets:?}");

    // Unsupported `events:chat` types get no ack (`typing` is not in this slice).
    let typing = json!({"chat_id": chat_id, "data": {"type": "typing", "data": {"typing": true}}});
    client.emit(4, "events:chat", &typing).await;
    let packets = client.collect(POLL_WAIT, QUIET_WAIT).await;
    assert_eq!(ack_frames(&packets), Vec::new(), "{packets:?}");
    assert_eq!(event_frames(&packets), Vec::new(), "{packets:?}");
}

#[tokio::test]
async fn send_to_sid_and_user_rooms_are_isolated() {
    let rt = TestRealtime::new();
    let (user_a, _, token_a) = rt.add_session("Ada").await;
    let (user_b, _, token_b) = rt.add_session("Zed").await;
    let (app, handle) = app_for(&rt);

    let (client_a, sid_a) = connect(&app, &token_a).await.expect("connect a");
    let (client_b, _) = connect(&app, &token_b).await.expect("connect b");

    handle
        .send_to_sid(
            &sid_a,
            "events",
            json!({"data": {"type": "access:updated"}}),
        )
        .await
        .unwrap();
    let events_a = event_frames(&client_a.collect(POLL_WAIT, QUIET_WAIT).await);
    assert_eq!(events_a.len(), 1);
    assert_eq!(
        event_frames(&client_b.poll(NO_PACKET_WAIT).await),
        Vec::new()
    );

    handle
        .send_to_user(
            user_a,
            "events",
            json!({"data": {"type": "notifications:changed"}}),
        )
        .await
        .unwrap();
    let events_a = event_frames(&client_a.collect(POLL_WAIT, QUIET_WAIT).await);
    assert_eq!(
        events_a[0].1,
        json!({"data": {"type": "notifications:changed"}})
    );
    assert_eq!(
        event_frames(&client_b.poll(NO_PACKET_WAIT).await),
        Vec::new()
    );

    handle
        .send_to_user(
            user_b,
            "events",
            json!({"data": {"type": "notifications:changed"}}),
        )
        .await
        .unwrap();
    let events_b = event_frames(&client_b.collect(POLL_WAIT, QUIET_WAIT).await);
    assert_eq!(
        events_b[0].1,
        json!({"data": {"type": "notifications:changed"}})
    );
    assert_eq!(
        event_frames(&client_a.poll(NO_PACKET_WAIT).await),
        Vec::new()
    );
}
