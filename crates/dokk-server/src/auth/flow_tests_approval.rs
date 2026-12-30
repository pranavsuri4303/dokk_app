//! Flow tests for the styled PKCE approval page and its cookie flags:
//! unauthenticated sign-in page, authenticated approve/deny page, XSS
//! escaping, unknown/expired sessions, and `Secure`-cookie gating.

use axum::body::Body;
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::{Request, StatusCode};
use axum::Router;
use chrono::{Duration, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::auth::flow_tests::{
    body_json, harness, json_req, send, signin, signup, CHALLENGE, REDIRECT, STATE,
};
use crate::store::SessionRecord;

async fn body_string(resp: axum::response::Response) -> String {
    let bytes = axum::body::to_bytes(resp.into_body(), 256 * 1024)
        .await
        .unwrap();
    String::from_utf8_lossy(&bytes).into_owned()
}

async fn pkce_request_named(app: &Router, name: &str) -> String {
    let req = json_req(
        "POST",
        "/api/v1/auths/sessions/requests",
        json!({"name": name, "redirect_uri": REDIRECT, "state": STATE, "code_challenge": CHALLENGE}),
    );
    let resp = send(app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    body_json(resp).await["session_id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn get_page(session_id: &str, cookie: Option<&str>) -> Request<Body> {
    let b = Request::builder()
        .method("GET")
        .uri(format!("/auth/sessions/{session_id}"));
    match cookie {
        Some(c) => b.header(COOKIE, c).body(Body::empty()).unwrap(),
        None => b.body(Body::empty()).unwrap(),
    }
}

#[tokio::test]
async fn unauthenticated_get_returns_signin_page_not_json() {
    let h = harness();
    let sid = pkce_request_named(&h.app, "Dokk Demo").await;

    let resp = send(&h.app, get_page(&sid, None)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let html = body_string(resp).await;
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("id=\"signin-form\""));
    assert!(html.contains("/api/v1/auths/signin"));
    assert!(html.contains("Dokk Demo"));
    assert!(
        !html.trim_start().starts_with('{'),
        "must not be JSON: {html}"
    );
}

#[tokio::test]
async fn authenticated_get_shows_user_and_approve_deny() {
    let h = harness();
    signup(&h.app, "a@test.local").await;
    let (_, _, cookie) = signin(&h.app, "a@test.local", "testpass123").await;
    let sid = pkce_request_named(&h.app, "Dokk Demo").await;

    let resp = send(&h.app, get_page(&sid, Some(&cookie))).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let html = body_string(resp).await;
    assert!(html.contains("Test User"), "user name shown: {html}");
    assert!(html.contains("a@test.local"), "user email shown: {html}");
    assert!(html.contains("Dokk Demo"), "app name shown: {html}");
    assert!(html.contains("value=\"approve\""));
    assert!(html.contains("value=\"deny\""));
    assert!(html.contains(&format!("/api/v1/auths/sessions/{sid}/authorize")));
}

#[tokio::test]
async fn xss_payload_escaped() {
    let h = harness();
    let payload = "<script>alert('x')</script>";
    let sid = pkce_request_named(&h.app, payload).await;

    let resp = send(&h.app, get_page(&sid, None)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let html = body_string(resp).await;
    assert!(!html.contains(payload), "raw payload leaked: {html}");
    assert!(html.contains("&lt;script&gt;"));
}

#[tokio::test]
async fn unknown_session_returns_friendly_page() {
    let h = harness();
    let sid = Uuid::now_v7().to_string();
    let resp = send(&h.app, get_page(&sid, None)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let html = body_string(resp).await;
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("no longer exists"), "{html}");
    assert!(!html.trim_start().starts_with('{'));
}

#[tokio::test]
async fn expired_session_returns_friendly_page() {
    let h = harness();
    let sid = Uuid::now_v7();
    h.sessions
        .insert(SessionRecord {
            id: sid,
            user_id: None,
            token_hash: None,
            refresh_token_hash: None,
            data: json!({"name": "Old", "redirect_uri": REDIRECT, "state": STATE}),
            expires_at: Utc::now() - Duration::seconds(60),
            idle_timeout_sec: None,
            created_at: Utc::now(),
        })
        .await;
    let resp = send(&h.app, get_page(&sid.to_string(), None)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let html = body_string(resp).await;
    assert!(html.contains("has expired"), "{html}");
}

#[tokio::test]
async fn cookie_flags_include_secure_only_when_https() {
    let h = harness();
    signup(&h.app, "a@test.local").await;

    let req = json_req(
        "POST",
        "/api/v1/auths/signin",
        json!({"email": "a@test.local", "password": "testpass123"}),
    );
    let resp = send(&h.app, req).await;
    let set_cookie = resp
        .headers()
        .get(SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_string();
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Lax"));
    assert!(set_cookie.contains("Path=/"));
    assert!(
        !set_cookie.contains("Secure"),
        "plain http must omit Secure"
    );

    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/auths/signin")
        .header("content-type", "application/json")
        .header("x-forwarded-proto", "https")
        .body(Body::from(
            json!({"email": "a@test.local", "password": "testpass123"}).to_string(),
        ))
        .unwrap();
    let resp = send(&h.app, req).await;
    let set_cookie = resp
        .headers()
        .get(SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_string();
    assert!(
        set_cookie.contains("Secure"),
        "https must set Secure: {set_cookie}"
    );
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Lax"));
    assert!(set_cookie.contains("Path=/"));
}
