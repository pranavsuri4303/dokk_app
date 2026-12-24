#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use axum::http::StatusCode;
use serde_json::json;

use crate::auth::flow_tests::{bearer_req, body_json, harness, json_req, send, signin, signup};

async fn create_user_and_token(app: &axum::Router, email: &str) -> String {
    signup(app, email).await;
    let (_, body, _) = signin(app, email, "testpass123").await;
    body["token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn folder_create_and_list() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;

    let create_req = bearer_req(
        "POST",
        "/api/v1/folders",
        &token,
        Some(json!({"name": "My Folder"})),
    );
    let resp = send(&h.app, create_req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let folder = body_json(resp).await;
    assert_eq!(folder["name"], "My Folder");
    let folder_id = folder["id"].as_str().unwrap().to_string();

    let list_req = bearer_req("GET", "/api/v1/folders", &token, None);
    let resp = send(&h.app, list_req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let list = body_json(resp).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["name"], "My Folder");

    let get_req = bearer_req("GET", &format!("/api/v1/folders/{folder_id}"), &token, None);
    let resp = send(&h.app, get_req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let got = body_json(resp).await;
    assert_eq!(got["id"], folder_id);
}

#[tokio::test]
async fn folder_create_nested_and_reparent() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;

    let create_parent = bearer_req(
        "POST",
        "/api/v1/folders",
        &token,
        Some(json!({"name": "Parent"})),
    );
    let parent = body_json(send(&h.app, create_parent).await).await;
    let parent_id = parent["id"].as_str().unwrap();

    let create_child = bearer_req(
        "POST",
        "/api/v1/folders",
        &token,
        Some(json!({"name": "Child", "parent_id": parent_id})),
    );
    let child = body_json(send(&h.app, create_child).await).await;
    let child_id = child["id"].as_str().unwrap();
    assert_eq!(child["parent_id"], parent_id);

    let reparent = bearer_req(
        "POST",
        &format!("/api/v1/folders/{child_id}/update/parent"),
        &token,
        Some(json!({"parent_id": null})),
    );
    let updated = body_json(send(&h.app, reparent).await).await;
    assert!(updated["parent_id"].is_null());
}

#[tokio::test]
async fn folder_update_and_delete() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;

    let create = bearer_req(
        "POST",
        "/api/v1/folders",
        &token,
        Some(json!({"name": "ToUpdate"})),
    );
    let f = body_json(send(&h.app, create).await).await;
    let fid = f["id"].as_str().unwrap();

    let update = bearer_req(
        "POST",
        &format!("/api/v1/folders/{fid}/update"),
        &token,
        Some(json!({"name": "Updated"})),
    );
    let updated = body_json(send(&h.app, update).await).await;
    assert_eq!(updated["name"], "Updated");

    let expand = bearer_req(
        "POST",
        &format!("/api/v1/folders/{fid}/update/expanded"),
        &token,
        Some(json!({"is_expanded": false})),
    );
    let expanded = body_json(send(&h.app, expand).await).await;
    assert_eq!(expanded["is_expanded"], false);

    let delete = bearer_req(
        "DELETE",
        &format!("/api/v1/folders/{fid}?delete_contents=true"),
        &token,
        None,
    );
    let resp = send(&h.app, delete).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await, true);

    let get = bearer_req("GET", &format!("/api/v1/folders/{fid}"), &token, None);
    assert_eq!(send(&h.app, get).await.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn folder_cross_user_ownership_rejected() {
    let h = harness();
    let token_a = create_user_and_token(&h.app, "a@test.local").await;
    h.signup_enabled
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let token_b = create_user_and_token(&h.app, "b@test.local").await;

    let create = bearer_req(
        "POST",
        "/api/v1/folders",
        &token_a,
        Some(json!({"name": "Private"})),
    );
    let f = body_json(send(&h.app, create).await).await;
    let fid = f["id"].as_str().unwrap();

    let get_b = bearer_req("GET", &format!("/api/v1/folders/{fid}"), &token_b, None);
    assert_eq!(send(&h.app, get_b).await.status(), StatusCode::NOT_FOUND);

    let update_b = bearer_req(
        "POST",
        &format!("/api/v1/folders/{fid}/update"),
        &token_b,
        Some(json!({"name": "Hijacked"})),
    );
    assert_eq!(send(&h.app, update_b).await.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn folder_duplicate_name_rejected() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;

    let _ = body_json(
        send(
            &h.app,
            bearer_req(
                "POST",
                "/api/v1/folders",
                &token,
                Some(json!({"name": "Work"})),
            ),
        )
        .await,
    )
    .await;

    let dup = bearer_req(
        "POST",
        "/api/v1/folders",
        &token,
        Some(json!({"name": "Work"})),
    );
    assert_eq!(send(&h.app, dup).await.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn folder_requires_auth() {
    let h = harness();
    let req = json_req("GET", "/api/v1/folders", json!({}));
    assert_eq!(send(&h.app, req).await.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn flow_folder_create_nest_list_reorder_delete() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;

    let root = body_json(
        send(
            &h.app,
            bearer_req(
                "POST",
                "/api/v1/folders",
                &token,
                Some(json!({"name": "Root"})),
            ),
        )
        .await,
    )
    .await;
    let root_id = root["id"].as_str().unwrap();

    let child = body_json(
        send(
            &h.app,
            bearer_req(
                "POST",
                "/api/v1/folders",
                &token,
                Some(json!({"name": "Child", "parent_id": root_id})),
            ),
        )
        .await,
    )
    .await;
    let child_id = child["id"].as_str().unwrap();
    assert_eq!(child["parent_id"], root_id);

    let list =
        body_json(send(&h.app, bearer_req("GET", "/api/v1/folders", &token, None)).await).await;
    assert_eq!(list.as_array().unwrap().len(), 2);

    let _ = body_json(
        send(
            &h.app,
            bearer_req(
                "POST",
                &format!("/api/v1/folders/{child_id}/update/parent"),
                &token,
                Some(json!({"parent_id": null})),
            ),
        )
        .await,
    )
    .await;

    let del = send(
        &h.app,
        bearer_req(
            "DELETE",
            &format!("/api/v1/folders/{child_id}?delete_contents=true"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(del.status(), StatusCode::OK);

    let get = send(
        &h.app,
        bearer_req("GET", &format!("/api/v1/folders/{child_id}"), &token, None),
    )
    .await;
    assert_eq!(get.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn folder_empty_name_rejected() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;

    let req = bearer_req(
        "POST",
        "/api/v1/folders",
        &token,
        Some(json!({"name": "   "})),
    );
    assert_eq!(send(&h.app, req).await.status(), StatusCode::BAD_REQUEST);
}
