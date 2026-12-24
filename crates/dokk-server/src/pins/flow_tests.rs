#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::assert_is_empty,
    clippy::single_char_pattern
)]
use axum::http::StatusCode;
use serde_json::json;

use crate::auth::flow_tests::{bearer_req, body_json, harness, send, signin, signup};

async fn create_user_and_token(app: &axum::Router, email: &str) -> String {
    signup(app, email).await;
    let (_, body, _) = signin(app, email, "testpass123").await;
    body["token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn pin_create_list_delete() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;
    let resource_id = "00000000-0000-0000-0000-000000000001";

    let create = bearer_req(
        "POST",
        "/api/v1/pins",
        &token,
        Some(json!({"resource_type": "folder", "resource_id": resource_id})),
    );
    let resp = send(&h.app, create).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await, true);

    let list = send(&h.app, bearer_req("GET", "/api/v1/pins", &token, None)).await;
    assert_eq!(list.status(), StatusCode::OK);
    let items = body_json(list).await;
    assert_eq!(items.as_array().unwrap().len(), 1);
    assert_eq!(items[0]["resource_type"], "folder");
    assert_eq!(items[0]["resource_id"], resource_id);

    let delete = send(
        &h.app,
        bearer_req(
            "DELETE",
            &format!("/api/v1/pins/folder/{resource_id}"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(delete.status(), StatusCode::OK);
    assert_eq!(body_json(delete).await, true);

    let list = send(&h.app, bearer_req("GET", "/api/v1/pins", &token, None)).await;
    assert!(body_json(list).await.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn pin_cross_user_ownership() {
    let h = harness();
    let token_a = create_user_and_token(&h.app, "a@test.local").await;
    h.signup_enabled
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let token_b = create_user_and_token(&h.app, "b@test.local").await;
    let resource_id = "00000000-0000-0000-0000-000000000002";

    let _ = send(
        &h.app,
        bearer_req(
            "POST",
            "/api/v1/pins",
            &token_a,
            Some(json!({"resource_type": "folder", "resource_id": resource_id})),
        ),
    )
    .await;

    let list_b = send(&h.app, bearer_req("GET", "/api/v1/pins", &token_b, None)).await;
    assert!(body_json(list_b).await.as_array().unwrap().is_empty());

    let delete_b = send(
        &h.app,
        bearer_req(
            "DELETE",
            &format!("/api/v1/pins/folder/{resource_id}"),
            &token_b,
            None,
        ),
    )
    .await;
    assert_eq!(delete_b.status(), StatusCode::OK);
    assert_eq!(body_json(delete_b).await, true);

    let list_a = send(&h.app, bearer_req("GET", "/api/v1/pins", &token_a, None)).await;
    assert_eq!(body_json(list_a).await.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn pin_invalid_resource_type_rejected() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;

    let req = bearer_req(
        "POST",
        "/api/v1/pins",
        &token,
        Some(
            json!({"resource_type": "chat", "resource_id": "00000000-0000-0000-0000-000000000003"}),
        ),
    );
    assert_eq!(send(&h.app, req).await.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn pin_requires_auth() {
    let h = harness();
    let req = crate::auth::flow_tests::json_req("GET", "/api/v1/pins", json!({}));
    assert_eq!(send(&h.app, req).await.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn pin_timestamp_is_rfc3339() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;
    let resource_id = "00000000-0000-0000-0000-000000000004";

    let _ = send(
        &h.app,
        bearer_req(
            "POST",
            "/api/v1/pins",
            &token,
            Some(json!({"resource_type": "folder", "resource_id": resource_id})),
        ),
    )
    .await;

    let list = send(&h.app, bearer_req("GET", "/api/v1/pins", &token, None)).await;
    let items = body_json(list).await;
    let pinned_at = items[0]["pinned_at"].as_str().unwrap();
    assert!(
        pinned_at.contains('T'),
        "pinned_at must be RFC3339: {pinned_at}"
    );
    assert!(
        pinned_at.contains('+') || pinned_at.contains('Z'),
        "pinned_at must have timezone: {pinned_at}"
    );
}

#[tokio::test]
async fn explicit_unpin_route_exists() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;
    let resource_id = "00000000-0000-0000-0000-000000000005";

    let _ = send(
        &h.app,
        bearer_req(
            "POST",
            "/api/v1/pins",
            &token,
            Some(json!({"resource_type": "note", "resource_id": resource_id})),
        ),
    )
    .await;

    let unping_req = bearer_req(
        "DELETE",
        &format!("/api/v1/pins/note/{resource_id}"),
        &token,
        None,
    );
    let resp = send(&h.app, unping_req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await, true);

    let list = send(&h.app, bearer_req("GET", "/api/v1/pins", &token, None)).await;
    assert!(body_json(list).await.as_array().unwrap().is_empty());
}
