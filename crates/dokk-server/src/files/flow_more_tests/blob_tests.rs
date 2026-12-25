//! Blob storage + content extraction flows for `/api/v1/files`.
#![allow(clippy::unwrap_used, clippy::too_many_lines)]
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::StatusCode;
use serde_json::json;

use crate::auth::flow_tests::{bearer_req, body_json, send};
use crate::files::extract::{ExtractResult, PlainTextExtractor, TextExtractor};
use crate::files::stubs;
use crate::knowledge::retrieval::file_text;
use crate::store::{ContentStatus, FileStore};

use super::super::flow_tests::{files_harness, raw_body, upload, user_token};

#[tokio::test]
async fn flow_upload_persists_blob_and_extracts_content_for_retrieval() {
    let h = files_harness();
    let token = user_token(&h, "a@test.local").await;
    let text = "# Rocket notes\n\nEngine facts for retrieval.";
    let f = upload(&h, &token, "/api/v1/files/", "notes.md", text.as_bytes()).await;
    assert_eq!(f["data"]["status"], "completed");
    assert_eq!(f["data"]["content"], text);
    let id_str = f["id"].as_str().unwrap();
    let id = uuid::Uuid::parse_str(id_str).unwrap();

    // Raw bytes persisted and downloadable via GET /content round-trip.
    assert_eq!(
        h.files.get_file_blob(id).await.unwrap().as_deref(),
        Some(text.as_bytes())
    );
    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/files/{id_str}/content"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(raw_body(resp).await, text);
    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/files/{id_str}/content?attachment=true"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(
        resp.headers()
            .get(CONTENT_DISPOSITION)
            .unwrap()
            .to_str()
            .unwrap(),
        "attachment; filename*=UTF-8''notes.md"
    );
    assert_eq!(raw_body(resp).await, text);

    // Extracted text lives at files.meta.content — the retrieval seam.
    let record = h.files.snapshot(id).unwrap();
    assert_eq!(record.meta.as_ref().unwrap()["content"], text);
    assert_eq!(file_text(&record).as_deref(), Some(text));

    // HTTP views of the extracted text.
    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/files/{id_str}/data/content"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await, json!({"content": text}));
    let detail = body_json(
        send(
            &h.app,
            bearer_req("GET", &format!("/api/v1/files/{id_str}"), &token, None),
        )
        .await,
    )
    .await;
    assert_eq!(detail["full_text"], true);
    assert_eq!(detail["data"]["content"], text);
    assert!(detail["meta"].get("content").is_none());

    // Named download serves the persisted blob as an attachment.
    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/files/{id_str}/content/notes.md"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(resp
        .headers()
        .get(CONTENT_DISPOSITION)
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("attachment;"));
    assert_eq!(raw_body(resp).await, text);

    // content=false omits the payload (data null, meta content stripped).
    let list = body_json(
        send(
            &h.app,
            bearer_req("GET", "/api/v1/files/?content=false", &token, None),
        )
        .await,
    )
    .await;
    assert!(list["items"][0]["data"].is_null());
    assert!(list["items"][0]["meta"].get("content").is_none());
    let list =
        body_json(send(&h.app, bearer_req("GET", "/api/v1/files/", &token, None)).await).await;
    assert_eq!(list["items"][0]["data"]["content"], text);
}

#[tokio::test]
async fn flow_binary_upload_persists_bytes_without_text() {
    let h = files_harness();
    let token = user_token(&h, "a@test.local").await;
    let bytes = b"%PDF-1.7\n\x00binary payload";
    let f = upload(&h, &token, "/api/v1/files/", "scan.pdf", bytes).await;
    assert_eq!(f["data"]["status"], "completed");
    assert!(f["data"].get("content").is_none(), "no extracted text: {f}");
    let id = uuid::Uuid::parse_str(f["id"].as_str().unwrap()).unwrap();
    assert_eq!(
        h.files.get_file_blob(id).await.unwrap().as_deref(),
        Some(&bytes[..])
    );
    let record = h.files.snapshot(id).unwrap();
    assert!(file_text(&record).is_none());
    assert!(record.meta.as_ref().unwrap().get("content").is_none());
    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/files/{id}/data/content"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(body_json(resp).await, json!({"content": ""}));
    // PDF filename → inline disposition and application/pdf media type.
    let resp = send(
        &h.app,
        bearer_req("GET", &format!("/api/v1/files/{id}/content"), &token, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers().get(CONTENT_TYPE).unwrap().to_str().unwrap(),
        "application/pdf"
    );
    assert!(resp
        .headers()
        .get(CONTENT_DISPOSITION)
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("inline;"));
    let got = axum::body::to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap();
    assert_eq!(&got[..], &bytes[..]);
}

#[tokio::test]
async fn flow_content_update_and_access_negatives() {
    let h = files_harness();
    let admin = user_token(&h, "a@test.local").await;
    let bob = user_token(&h, "b@test.local").await;
    let carol = user_token(&h, "c@test.local").await;
    let id = upload(&h, &bob, "/api/v1/files/", "bob.txt", b"bob original").await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let uuid = uuid::Uuid::parse_str(&id).unwrap();
    let update = format!("/api/v1/files/{id}/data/content/update");

    let resp = send(
        &h.app,
        bearer_req(
            "POST",
            &update,
            &bob,
            Some(json!({"content": "bob edited"})),
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await, json!({"content": "bob edited"}));
    let record = h.files.snapshot(uuid).unwrap();
    assert_eq!(file_text(&record).as_deref(), Some("bob edited"));

    let resp = send(
        &h.app,
        bearer_req("POST", &update, &bob, Some(json!({"content": "   "}))),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    assert!(body_json(resp).await["error"]
        .as_str()
        .unwrap()
        .contains("empty"));

    for req in [
        bearer_req(
            "GET",
            &format!("/api/v1/files/{id}/data/content"),
            &carol,
            None,
        ),
        bearer_req("GET", &format!("/api/v1/files/{id}/content"), &carol, None),
        bearer_req(
            "GET",
            &format!("/api/v1/files/{id}/content/bob.txt"),
            &carol,
            None,
        ),
        bearer_req(
            "GET",
            &format!("/api/v1/files/{id}/content/html"),
            &carol,
            None,
        ),
        bearer_req("POST", &update, &carol, Some(json!({"content": "hijack"}))),
    ] {
        assert_eq!(send(&h.app, req).await.status(), StatusCode::NOT_FOUND);
    }
    assert_eq!(
        file_text(&h.files.snapshot(uuid).unwrap()).as_deref(),
        Some("bob edited")
    );

    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/files/{id}/data/content"),
            &admin,
            None,
        ),
    )
    .await;
    assert_eq!(body_json(resp).await, json!({"content": "bob edited"}));

    // /content/html hard gate: the FILE OWNER must be an admin.
    let resp = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/files/{id}/content/html"),
            &admin,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND, "bob is not admin");
    let admin_file = upload(&h, &admin, "/api/v1/files/", "admin.html", b"<h1>hi</h1>").await;
    let admin_id = admin_file["id"].as_str().unwrap();
    let html_uri = format!("/api/v1/files/{admin_id}/content/html");
    let resp = send(&h.app, bearer_req("GET", &html_uri, &admin, None)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(raw_body(resp).await, "<h1>hi</h1>");
    assert_eq!(
        send(&h.app, bearer_req("GET", &html_uri, &bob, None))
            .await
            .status(),
        StatusCode::NOT_FOUND
    );

    let ghost = uuid::Uuid::now_v7();
    for uri in [
        format!("/api/v1/files/{ghost}/data/content"),
        format!("/api/v1/files/{ghost}/content"),
        format!("/api/v1/files/{ghost}/content/x.txt"),
        format!("/api/v1/files/{ghost}/content/html"),
    ] {
        assert_eq!(
            send(&h.app, bearer_req("GET", &uri, &admin, None))
                .await
                .status(),
            StatusCode::NOT_FOUND,
            "{uri}"
        );
    }
}

struct FailingExtractor;

impl TextExtractor for FailingExtractor {
    fn extract(
        &self,
        _filename: &str,
        _content_type: Option<&str>,
        _bytes: &[u8],
    ) -> ExtractResult {
        Err("boom extractor".into())
    }
}

#[tokio::test]
async fn flow_extraction_failure_marks_error_and_retry_recovers() {
    let h = files_harness();
    let token = user_token(&h, "a@test.local").await;
    let f = upload(
        &h,
        &token,
        "/api/v1/files/?process=false",
        "a.txt",
        b"hello",
    )
    .await;
    let id = uuid::Uuid::parse_str(f["id"].as_str().unwrap()).unwrap();
    let pending = h.files.snapshot(id).unwrap();

    let failed = stubs::process_file_with(&h.state, pending, &FailingExtractor)
        .await
        .unwrap();
    assert_eq!(failed.content_status, ContentStatus::Error);
    assert_eq!(failed.meta.as_ref().unwrap()["error"], "boom extractor");
    assert!(failed.meta.as_ref().unwrap().get("content").is_none());
    let status = body_json(
        send(
            &h.app,
            bearer_req(
                "GET",
                &format!("/api/v1/files/{id}/process/status"),
                &token,
                None,
            ),
        )
        .await,
    )
    .await;
    assert_eq!(
        status,
        json!({"status": "failed", "error": "boom extractor"})
    );

    let recovered = stubs::process_file_with(&h.state, failed, &PlainTextExtractor)
        .await
        .unwrap();
    assert_eq!(recovered.content_status, ContentStatus::Ready);
    assert!(recovered.meta.as_ref().unwrap().get("error").is_none());
    assert_eq!(recovered.meta.as_ref().unwrap()["content"], "hello");
    assert_eq!(file_text(&recovered).as_deref(), Some("hello"));
}
