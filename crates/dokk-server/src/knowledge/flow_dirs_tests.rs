#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::unwrap_used,
    clippy::assert_is_empty,
    clippy::too_many_lines,
    clippy::doc_markdown
)]
use axum::http::StatusCode;
use serde_json::json;
use uuid::Uuid;

use crate::knowledge::flow_tests::{create_kb, delete, get, knowledge_harness, post, signup_user};

#[tokio::test]
async fn knowledge_directories_and_reset_flow() {
    let h = knowledge_harness();
    let (_, admin) = signup_user(&h, "admin@test.local").await;
    let kb = create_kb(&h.app, &admin, json!({"name": "Tree", "description": "d"})).await;
    let id = kb["id"].as_str().unwrap().to_string();

    let (status, docs) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/dirs/create"),
        &admin,
        json!({"name": "docs"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(docs["name"], "docs");
    assert!(docs["parent_id"].is_null());
    assert!(docs["created_at"].is_i64());
    let docs_id = docs["id"].as_str().unwrap().to_string();

    let (status, sub) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/dirs/create"),
        &admin,
        json!({"name": "sub", "parent_id": docs_id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(sub["parent_id"], docs_id);
    let sub_id = sub["id"].as_str().unwrap().to_string();

    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/dirs/create"),
        &admin,
        json!({"name": "docs"}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/dirs/create"),
        &admin,
        json!({"name": "x", "parent_id": Uuid::now_v7().to_string()}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, renamed) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/dirs/{sub_id}/update"),
        &admin,
        json!({"name": "sub2", "parent_id": "__unset__"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(renamed["name"], "sub2");
    assert_eq!(renamed["parent_id"], docs_id);

    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/dirs/{docs_id}/update"),
        &admin,
        json!({"parent_id": sub_id}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, moved) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/dirs/{sub_id}/update"),
        &admin,
        json!({"parent_id": null}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(moved["parent_id"].is_null());

    let (status, list) = get(&h.app, &format!("/api/v1/knowledge/{id}/files"), &admin).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["directories"].as_array().unwrap().len(), 2);

    let (status, deleted) = delete(
        &h.app,
        &format!("/api/v1/knowledge/{id}/dirs/{sub_id}/delete"),
        &admin,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(deleted["status"], true);
    assert!(deleted["file_ids"].as_array().unwrap().is_empty());

    // reset?include_directories=false keeps directories; default clears them.
    let (status, reset) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/reset?include_directories=false"),
        &admin,
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(reset["files"].is_null());
    let (_, list) = get(&h.app, &format!("/api/v1/knowledge/{id}/files"), &admin).await;
    assert_eq!(list["directories"].as_array().unwrap().len(), 1);

    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/reset"),
        &admin,
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, list) = get(&h.app, &format!("/api/v1/knowledge/{id}/files"), &admin).await;
    assert!(list["directories"].as_array().unwrap().is_empty());

    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{}/reset", Uuid::now_v7()),
        &admin,
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
