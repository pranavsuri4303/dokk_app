//! Flow integration tests for chat endpoints against `build_router` with mock stores.
#![allow(clippy::doc_markdown)]
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use serde_json::json;
use tower::ServiceExt;
use uuid::Uuid;

use crate::auth::flow_tests::{bearer_req, body_json, harness, signin, signup};

async fn auth_token(app: &Router) -> String {
    signup(app, "chat-tester@test.local").await;
    let (_, body, _) = signin(app, "chat-tester@test.local", "testpass123").await;
    body["token"].as_str().unwrap().to_string()
}

async fn create_test_chat(app: &Router, token: &str, title: &str) -> String {
    let req = bearer_req(
        "POST",
        "/api/v1/chats/new",
        token,
        Some(json!({"chat": {"title": title}})),
    );
    let resp = app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    body_json(resp).await["id"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn create_and_get_chat() {
    let h = harness();
    let token = auth_token(&h.app).await;
    let req = bearer_req(
        "POST",
        "/api/v1/chats/new",
        &token,
        Some(json!({"chat": {"title": "Test Chat", "timestamp": 1_735_000_000_000_i64}})),
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    let chat_id = body["id"].as_str().unwrap().to_string();
    assert!(body["user_id"].as_str().is_some());
    assert_eq!(body["title"], "Test Chat");
    let req = bearer_req("GET", &format!("/api/v1/chats/{chat_id}"), &token, None);
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["id"], chat_id);
}

#[tokio::test]
async fn list_chats_with_filters() {
    let h = harness();
    let token = auth_token(&h.app).await;
    for i in 0..3 {
        let req = bearer_req(
            "POST",
            "/api/v1/chats/new",
            &token,
            Some(json!({"chat": {"title": format!("Chat {i}")}})),
        );
        let resp = h.app.clone().oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }
    let req = bearer_req("GET", "/api/v1/chats/?status=all", &token, None);
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(body_json(resp).await.as_array().unwrap().len() >= 3);
}

#[tokio::test]
async fn update_and_delete_chat() {
    let h = harness();
    let token = auth_token(&h.app).await;
    let req = bearer_req(
        "POST",
        "/api/v1/chats/new",
        &token,
        Some(json!({"chat": {"title": "To Update"}})),
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    let chat_id = body_json(resp).await["id"].as_str().unwrap().to_string();
    let req = bearer_req(
        "POST",
        &format!("/api/v1/chats/{chat_id}"),
        &token,
        Some(json!({"chat": {"title": "Updated Title"}, "title": "Updated Title"})),
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["title"], "Updated Title");
    let req = bearer_req("DELETE", &format!("/api/v1/chats/{chat_id}"), &token, None);
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(body_json(resp).await.as_bool().unwrap());
    let req = bearer_req("GET", &format!("/api/v1/chats/{chat_id}"), &token, None);
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn pin_toggle_flow() {
    let h = harness();
    let token = auth_token(&h.app).await;
    let chat_id = create_test_chat(&h.app, &token, "Pin Test").await;
    let req = bearer_req(
        "GET",
        &format!("/api/v1/chats/{chat_id}/pinned"),
        &token,
        None,
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let pinned = body_json(resp).await;
    assert!(pinned.is_null() || pinned.as_bool() == Some(false));
    let req = bearer_req(
        "POST",
        &format!("/api/v1/chats/{chat_id}/pin"),
        &token,
        None,
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["pinned"], true);
    let req = bearer_req(
        "POST",
        &format!("/api/v1/chats/{chat_id}/pin"),
        &token,
        None,
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(body_json(resp).await["pinned"], false);
}

#[tokio::test]
async fn folder_assign_flow() {
    let h = harness();
    let token = auth_token(&h.app).await;
    let chat_id = create_test_chat(&h.app, &token, "Folder Test").await;
    let folder_id = Uuid::now_v7().to_string();
    let req = bearer_req(
        "POST",
        &format!("/api/v1/chats/{chat_id}/folder"),
        &token,
        Some(json!({"folder_id": folder_id})),
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await["folder_id"], folder_id);
    let req = bearer_req(
        "POST",
        &format!("/api/v1/chats/{chat_id}/folder"),
        &token,
        Some(json!({"folder_id": null})),
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert!(body_json(resp).await["folder_id"].is_null());
}

#[tokio::test]
async fn cross_user_ownership_rejected() {
    let h = harness();
    // First user becomes admin and disables signup. Re-enable for user B.
    let token_a = {
        signup(&h.app, "user-a@test.local").await;
        let (_, body, _) = signin(&h.app, "user-a@test.local", "testpass123").await;
        body["token"].as_str().unwrap().to_string()
    };
    // First signup flips this off. Re-enable for the second user.
    h.signup_enabled
        .store(true, std::sync::atomic::Ordering::SeqCst);
    signup(&h.app, "user-b@test.local").await;
    let (_, body, _) = signin(&h.app, "user-b@test.local", "testpass123").await;
    let token_b = body["token"].as_str().unwrap().to_string();
    let req = bearer_req(
        "POST",
        "/api/v1/chats/new",
        &token_a,
        Some(json!({"chat": {"title": "A's Private"}})),
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    let chat_id = body_json(resp).await["id"].as_str().unwrap().to_string();
    let req = bearer_req("GET", &format!("/api/v1/chats/{chat_id}"), &token_b, None);
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    let req = bearer_req(
        "DELETE",
        &format!("/api/v1/chats/{chat_id}"),
        &token_b,
        None,
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn chat_unauthenticated_rejected() {
    let h = harness();
    let req = Request::builder()
        .uri("/api/v1/chats/")
        .body(Body::empty())
        .unwrap();
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn children_endpoint_returns_not_found_for_missing_chat() {
    let h = harness();
    let token = auth_token(&h.app).await;
    let cid = Uuid::now_v7().to_string();
    let req = bearer_req(
        "GET",
        &format!("/api/v1/chats/{cid}/children"),
        &token,
        None,
    );
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn get_chat_includes_history_dag_from_messages() {
    use crate::store::MessageRecord;
    use chrono::{Duration, Utc};

    let h = harness();
    let token = auth_token(&h.app).await;
    let chat_id = create_test_chat(&h.app, &token, "History Chat").await;
    let cid: Uuid = chat_id.parse().unwrap();
    let user_msg = Uuid::now_v7();
    let assistant_msg = Uuid::now_v7();
    let now = Utc::now();
    let node = |id: Uuid, parent: Option<Uuid>, role: &str, content: &str, at| MessageRecord {
        id,
        chat_id: cid,
        user_id: None,
        parent_id: parent,
        role: role.to_string(),
        content: Some(json!(content)),
        output: None,
        model_id: Some("aliyun:test".into()),
        files: None,
        sources: None,
        meta: None,
        usage: None,
        error: None,
        status_history: None,
        done: Some(true),
        created_at: at,
        updated_at: at,
    };
    h.messages
        .insert_message(node(user_msg, None, "user", "Hello there", now))
        .await;
    h.messages
        .insert_message(node(
            assistant_msg,
            Some(user_msg),
            "assistant",
            "Hi back",
            now + Duration::seconds(1),
        ))
        .await;

    let req = bearer_req("GET", &format!("/api/v1/chats/{chat_id}"), &token, None);
    let resp = h.app.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    let history = &body["chat"]["history"];
    let user_key = user_msg.to_string();
    let assistant_key = assistant_msg.to_string();
    assert_eq!(history["currentId"], assistant_key);
    assert_eq!(history["messages"][&user_key]["role"], "user");
    assert_eq!(history["messages"][&user_key]["content"], "Hello there");
    assert_eq!(
        history["messages"][&user_key]["childrenIds"],
        json!([assistant_key])
    );
    assert_eq!(history["messages"][&assistant_key]["parentId"], user_key);
    assert_eq!(history["messages"][&assistant_key]["content"], "Hi back");
    assert_eq!(history["messages"][&assistant_key]["done"], true);
}
