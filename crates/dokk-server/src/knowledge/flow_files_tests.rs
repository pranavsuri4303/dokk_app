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
use chrono::Utc;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::knowledge::flow_tests::{
    create_kb, get, knowledge_harness, post, signup_user, verified_user, KnowledgeHarness,
};
use crate::store::knowledge_chunks::KnowledgeChunkStore;
use crate::store::{ContentStatus, FileRecord, FileStore};

async fn seed_file(
    h: &KnowledgeHarness,
    user: Uuid,
    filename: &str,
    content: Option<&str>,
    status: ContentStatus,
) -> FileRecord {
    let now = Utc::now();
    let mut meta = json!({"name": filename, "content_type": "text/plain", "size": 12});
    if let Some(c) = content {
        meta["content"] = json!(c);
    }
    let record = FileRecord {
        id: Uuid::now_v7(),
        user_id: user,
        hash: None,
        filename: filename.into(),
        path: None,
        content_status: status,
        meta: Some(meta),
        created_at: now,
        updated_at: now,
    };
    h.files.create_file(record.clone()).await.unwrap();
    record
}

fn file_content(file: &FileRecord) -> &str {
    file.meta
        .as_ref()
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .unwrap_or("")
}

#[tokio::test]
async fn knowledge_file_add_list_move_and_search_flow() {
    let h = knowledge_harness();
    let (admin_id, admin) = signup_user(&h, "admin@test.local").await;
    let (member_id, member) = verified_user(&h, "member@test.local").await;
    let kb = create_kb(&h.app, &admin, json!({"name": "Files", "description": "d"})).await;
    let id = kb["id"].as_str().unwrap().to_string();
    let alpha = seed_file(
        &h,
        admin_id,
        "alpha.txt",
        Some("alpha alpha rocket engine notes"),
        ContentStatus::Ready,
    )
    .await;
    let beta = seed_file(
        &h,
        admin_id,
        "beta.txt",
        Some("beta ocean garden"),
        ContentStatus::Ready,
    )
    .await;
    let pending = seed_file(
        &h,
        admin_id,
        "pending.txt",
        Some("x"),
        ContentStatus::Pending,
    )
    .await;
    assert!(!file_content(&alpha).is_empty());

    // Add alpha: links, indexes one chunk, and returns FileMetadataResponse.
    let (status, added) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/add"),
        &admin,
        json!({"file_id": alpha.id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "add failed: {added}");
    assert_eq!(added["files"].as_array().unwrap().len(), 1);
    assert_eq!(added["files"][0]["id"], alpha.id.to_string());
    assert!(added["files"][0]["created_at"].is_i64());
    assert_eq!(added["write_access"], false);
    assert_eq!(
        h.chunks
            .count_chunks(Uuid::parse_str(&id).unwrap())
            .await
            .unwrap(),
        1
    );
    let stored = h.chunks.stored(Uuid::parse_str(&id).unwrap(), alpha.id);
    assert_eq!(stored.len(), 1);
    assert!(stored[0].content.contains("rocket"));

    // Re-adding is idempotent: the link count and chunk count stay at one.
    let (status, again) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/add"),
        &admin,
        json!({"file_id": alpha.id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(again["files"].as_array().unwrap().len(), 1);
    assert_eq!(
        h.chunks
            .count_chunks(Uuid::parse_str(&id).unwrap())
            .await
            .unwrap(),
        1
    );

    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/add"),
        &admin,
        json!({"file_id": pending.id}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/add"),
        &admin,
        json!({"file_id": Uuid::now_v7()}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/add"),
        &admin,
        json!({"file_id": beta.id, "directory_id": Uuid::now_v7()}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // File list shape.
    let (status, files) = get(&h.app, &format!("/api/v1/knowledge/{id}/files"), &admin).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(files["total"], 1);
    let item = &files["items"][0];
    assert_eq!(item["id"], alpha.id.to_string());
    assert_eq!(item["filename"], "alpha.txt");
    assert!(item["directory_id"].is_null());
    assert_eq!(item["directory_path"], "");
    assert_eq!(item["has_original"], false);
    assert_eq!(item["user"]["id"], admin_id.to_string());
    assert!(files["directories"].as_array().unwrap().is_empty());

    // Directory tree + move.
    let (status, docs) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/dirs/create"),
        &admin,
        json!({"name": "docs"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let docs_id = docs["id"].as_str().unwrap().to_string();
    let (status, moved) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/move"),
        &admin,
        json!({"file_id": alpha.id, "directory_id": docs_id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(moved["status"], true);
    let (_, in_dir) = get(
        &h.app,
        &format!("/api/v1/knowledge/{id}/files?directory_id={docs_id}"),
        &admin,
    )
    .await;
    assert_eq!(in_dir["total"], 1);
    assert_eq!(in_dir["items"][0]["directory_path"], "docs");
    assert_eq!(in_dir["breadcrumbs"].as_array().unwrap().len(), 1);
    let (_, root_only) = get(
        &h.app,
        &format!("/api/v1/knowledge/{id}/files?directory_id="),
        &admin,
    )
    .await;
    assert_eq!(root_only["total"], 0);
    assert_eq!(root_only["directories"].as_array().unwrap().len(), 1);

    // Query filters on the KB listing.
    let (_, hit) = get(
        &h.app,
        &format!("/api/v1/knowledge/{id}/files?query=alpha"),
        &admin,
    )
    .await;
    assert_eq!(hit["total"], 1);
    let (_, content_hit) = get(
        &h.app,
        &format!("/api/v1/knowledge/{id}/files?query=rocket&include_content=true"),
        &admin,
    )
    .await;
    assert_eq!(content_hit["total"], 1);
    let (_, content_miss) = get(
        &h.app,
        &format!("/api/v1/knowledge/{id}/files?query=rocket"),
        &admin,
    )
    .await;
    assert_eq!(content_miss["total"], 0);
    let (_, miss) = get(
        &h.app,
        &format!("/api/v1/knowledge/{id}/files?query=zzz"),
        &admin,
    )
    .await;
    assert_eq!(miss["total"], 0);
    let (status, ordered) = get(
        &h.app,
        &format!("/api/v1/knowledge/{id}/files?order_by=name&direction=desc"),
        &admin,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ordered["total"], 1);

    // Cross-KB file search carries the owning KB as `collection`.
    let (_, found) = get(&h.app, "/api/v1/knowledge/search/files?query=alpha", &admin).await;
    assert_eq!(found["total"], 1);
    assert_eq!(found["items"][0]["id"], alpha.id.to_string());
    assert_eq!(found["items"][0]["collection"]["id"], id);
    let (_, none) = get(&h.app, "/api/v1/knowledge/search/files?query=zzz", &admin).await;
    assert_eq!(none["total"], 0);

    // Read/write gates on file routes.
    let (status, _) = get(&h.app, &format!("/api/v1/knowledge/{id}/files"), &member).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/add"),
        &member,
        json!({"file_id": beta.id}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/access/update"),
        &admin,
        json!({"access_grants": [
            {"principal_type": "user", "principal_id": member_id.to_string(), "permission": "read"}
        ]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, shared_files) =
        get(&h.app, &format!("/api/v1/knowledge/{id}/files"), &member).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(shared_files["total"], 1);
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/add"),
        &member,
        json!({"file_id": beta.id}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/access/update"),
        &admin,
        json!({"access_grants": [
            {"principal_type": "user", "principal_id": member_id.to_string(), "permission": "write"}
        ]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    // A member cannot link a file they cannot read (owner/admin only for files).
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/add"),
        &member,
        json!({"file_id": beta.id}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let member_file = seed_file(
        &h,
        member_id,
        "member.txt",
        Some("member notes"),
        ContentStatus::Ready,
    )
    .await;
    let (status, added_member) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/add"),
        &member,
        json!({"file_id": member_file.id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "member add failed: {added_member}");
}

#[tokio::test]
async fn knowledge_file_batch_validate_remove_and_reset_flow() {
    let h = knowledge_harness();
    let (admin_id, admin) = signup_user(&h, "admin@test.local").await;
    let kb = create_kb(
        &h.app,
        &admin,
        json!({"name": "Batch", "description": "d", "meta": {"max_file_count": 2}}),
    )
    .await;
    let id = kb["id"].as_str().unwrap().to_string();
    let kb_uuid = Uuid::parse_str(&id).unwrap();
    let f1 = seed_file(
        &h,
        admin_id,
        "one.txt",
        Some("first document"),
        ContentStatus::Ready,
    )
    .await;
    let f2 = seed_file(
        &h,
        admin_id,
        "two.txt",
        Some("second document"),
        ContentStatus::Ready,
    )
    .await;
    let f3 = seed_file(
        &h,
        admin_id,
        "three.txt",
        Some("third document"),
        ContentStatus::Ready,
    )
    .await;

    // Validate preflight: limits, removed-file credits, unknown KB.
    let (status, ok) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/files/validate"),
        &admin,
        json!({"count": 2, "file_size": 10}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ok, json!({"status": true}));
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/files/validate"),
        &admin,
        json!({"count": 3}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/files/validate"),
        &admin,
        json!({"count": 1, "removed_file_ids": [f1.id.to_string()]}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{}/files/validate", Uuid::now_v7()),
        &admin,
        json!({"count": 1}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Batch add two files: bare array body, both processed.
    let (status, batch) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/files/batch/add"),
        &admin,
        json!([{"file_id": f1.id}, {"file_id": f2.id, "directory_id": null}]),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "batch failed: {batch}");
    assert_eq!(batch["files"].as_array().unwrap().len(), 2);
    assert!(batch.get("warnings").is_none());
    assert_eq!(h.chunks.count_chunks(kb_uuid).await.unwrap(), 2);

    // Re-sending already linked files yields an empty files list.
    let (status, dup) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/files/batch/add"),
        &admin,
        json!([{"file_id": f1.id}]),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(dup["files"].as_array().unwrap().is_empty());

    // Unknown file in a batch is a hard 400.
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/files/batch/add"),
        &admin,
        json!([{"file_id": Uuid::now_v7()}]),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Capacity: third file exceeds meta.max_file_count = 2.
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/add"),
        &admin,
        json!({"file_id": f3.id}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Re-index keeps one chunk per file.
    let (status, updated) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/update"),
        &admin,
        json!({"file_id": f1.id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["files"].as_array().unwrap().len(), 1);
    assert_eq!(h.chunks.stored(kb_uuid, f1.id).len(), 1);

    // Remove with delete_file=false keeps the file row; chunks are cleared.
    let (status, removed) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/remove?delete_file=false"),
        &admin,
        json!({"file_id": f1.id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(removed["files"].as_array().unwrap().is_empty());
    assert!(h.files.get_file(f1.id).await.unwrap().is_some());
    assert!(h.chunks.stored(kb_uuid, f1.id).is_empty());

    // Re-add f1 fills the freed slot; removing f2 with the default deletes the file.
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/add"),
        &admin,
        json!({"file_id": f1.id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/file/remove"),
        &admin,
        json!({"file_id": f2.id}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(h.files.get_file(f2.id).await.unwrap().is_none());

    // Reset unlinks everything, clears chunks, and deletes the caller's files.
    let (status, reset) = post(
        &h.app,
        &format!("/api/v1/knowledge/{id}/reset"),
        &admin,
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(reset["files"].is_null());
    assert_eq!(h.chunks.count_chunks(kb_uuid).await.unwrap(), 0);
    assert!(h.files.get_file(f1.id).await.unwrap().is_none());
    assert!(h.files.get_file(f3.id).await.unwrap().is_some());
    let (_, files) = get(&h.app, &format!("/api/v1/knowledge/{id}/files"), &admin).await;
    assert_eq!(files["total"], 0);
}
