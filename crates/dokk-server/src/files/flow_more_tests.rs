//! Multi-step flow integration tests for `/api/v1/files`: upload/dedup, status
//! transitions, ownership/admin negatives, stubs and auth — mock stores via
//! `oneshot`.
#![allow(clippy::unwrap_used)]
use axum::body::Body;
use axum::http::{header::CONTENT_TYPE, Request, StatusCode};
use serde_json::json;

use crate::auth::flow_tests::{bearer_req, body_json, send};
use crate::store::{ContentStatus, FileStore};

use super::flow_tests::{
    files_harness, multipart_body, multipart_request, raw_body, upload, upload_req, user_token,
    BOUNDARY,
};

#[tokio::test]
async fn flow_upload_dedups_by_hash_per_user() {
    let h = files_harness();
    let token = user_token(&h, "a@test.local").await;
    let first = upload(
        &h,
        &token,
        "/api/v1/files/?process=false",
        "a.txt",
        b"hello",
    )
    .await;
    let second = upload(&h, &token, "/api/v1/files/", "copy.txt", b"hello").await;
    assert_eq!(first["id"], second["id"], "same bytes dedup to one row");
    // Dedup of a pending row with process=true advances it.
    assert_eq!(second["data"]["status"], "completed");
    assert_eq!(second["status"], true);
    let list =
        body_json(send(&h.app, bearer_req("GET", "/api/v1/files/", &token, None)).await).await;
    assert_eq!(list["total"], 1);

    // Client-supplied metadata.file_hash wins over the computed SHA-256.
    let m = Some("{\"file_hash\":\"client-hash\"}");
    let a = send(
        &h.app,
        multipart_request("/api/v1/files/", Some(&token), "one.txt", b"content-a", m),
    )
    .await;
    let a = body_json(a).await;
    assert_eq!(a["hash"], "client-hash");
    let b = send(
        &h.app,
        multipart_request("/api/v1/files/", Some(&token), "two.txt", b"content-b", m),
    )
    .await;
    assert_eq!(body_json(b).await["id"], a["id"]);
}

#[tokio::test]
async fn flow_upload_rejects_bad_requests() {
    let h = files_harness();
    let token = user_token(&h, "a@test.local").await;

    for bad_meta in ["not-json", "[1,2]", ""] {
        let resp = send(
            &h.app,
            multipart_request(
                "/api/v1/files/",
                Some(&token),
                "a.txt",
                b"x",
                Some(bad_meta),
            ),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST, "meta {bad_meta:?}");
        let err = body_json(resp).await;
        assert_eq!(err["error"], "Invalid metadata format", "meta {bad_meta:?}");
    }

    // Missing file part.
    let body = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"metadata\"\r\n\r\n{{}}\r\n--{BOUNDARY}--\r\n"
    );
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/files/")
        .header("Authorization", format!("Bearer {token}"))
        .header(
            CONTENT_TYPE,
            format!("multipart/form-data; boundary={BOUNDARY}"),
        )
        .body(Body::from(body))
        .unwrap();
    assert_eq!(send(&h.app, req).await.status(), StatusCode::BAD_REQUEST);

    // Non-multipart content type.
    let resp = send(
        &h.app,
        bearer_req("POST", "/api/v1/files/", &token, Some(json!({}))),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // Empty filename.
    let resp = send(&h.app, upload_req("/api/v1/files/", &token, "", b"x")).await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // Path traversal is reduced to the basename.
    let f = upload(
        &h,
        &token,
        "/api/v1/files/?process=false",
        "../../etc/passwd",
        b"x",
    )
    .await;
    assert_eq!(f["filename"], "passwd");
}

#[tokio::test]
async fn flow_process_status_maps_error_transitions() {
    let h = files_harness();
    let token = user_token(&h, "a@test.local").await;
    let id = upload(&h, &token, "/api/v1/files/?process=false", "a.txt", b"hi").await["id"]
        .as_str()
        .unwrap()
        .to_string();
    let uuid = uuid::Uuid::parse_str(&id).unwrap();
    let status_uri = format!("/api/v1/files/{id}/process/status");

    let s = body_json(send(&h.app, bearer_req("GET", &status_uri, &token, None)).await).await;
    assert_eq!(s, json!({"status": "pending", "error": null}));

    h.files
        .update_content_status(uuid, ContentStatus::Processing, None)
        .await
        .unwrap();
    let s = body_json(send(&h.app, bearer_req("GET", &status_uri, &token, None)).await).await;
    assert_eq!(s["status"], "processing");

    h.files
        .update_content_status(uuid, ContentStatus::Error, Some("extract failed"))
        .await
        .unwrap();
    let s = body_json(send(&h.app, bearer_req("GET", &status_uri, &token, None)).await).await;
    assert_eq!(s, json!({"status": "failed", "error": "extract failed"}));
    let detail = body_json(
        send(
            &h.app,
            bearer_req("GET", &format!("/api/v1/files/{id}"), &token, None),
        )
        .await,
    )
    .await;
    assert_eq!(detail["data"]["status"], "failed");
    assert_eq!(detail["data"]["error"], "extract failed");

    // SSE reports the failed terminal state with its error.
    let resp = send(
        &h.app,
        bearer_req("GET", &format!("{status_uri}?stream=true"), &token, None),
    )
    .await;
    let body = raw_body(resp).await;
    assert!(body.contains("\"status\":\"failed\""), "{body}");
    assert!(body.contains("extract failed"), "{body}");

    // Retry clears the error and completes.
    h.files
        .update_content_status(uuid, ContentStatus::Processing, None)
        .await
        .unwrap();
    h.files
        .update_content_status(uuid, ContentStatus::Ready, None)
        .await
        .unwrap();
    let s = body_json(send(&h.app, bearer_req("GET", &status_uri, &token, None)).await).await;
    assert_eq!(s, json!({"status": "completed", "error": null}));
}

#[tokio::test]
async fn flow_cross_user_ownership_rejected() {
    let h = files_harness();
    // The first signup becomes admin; Bob and Carol stay pending non-admins.
    let _admin = user_token(&h, "a@test.local").await;
    let bob = user_token(&h, "b@test.local").await;
    let carol = user_token(&h, "c@test.local").await;
    let id = upload(
        &h,
        &bob,
        "/api/v1/files/?process=false",
        "secret.txt",
        b"bob",
    )
    .await["id"]
        .as_str()
        .unwrap()
        .to_string();

    for req in [
        bearer_req("GET", &format!("/api/v1/files/{id}"), &carol, None),
        bearer_req(
            "POST",
            &format!("/api/v1/files/{id}/rename"),
            &carol,
            Some(json!({"filename": "stolen.txt"})),
        ),
        bearer_req("DELETE", &format!("/api/v1/files/{id}"), &carol, None),
        bearer_req(
            "GET",
            &format!("/api/v1/files/{id}/process/status"),
            &carol,
            None,
        ),
    ] {
        assert_eq!(send(&h.app, req).await.status(), StatusCode::NOT_FOUND);
    }
    let resp = send(&h.app, bearer_req("GET", "/api/v1/files/", &carol, None)).await;
    assert_eq!(body_json(resp).await, json!({"items": [], "total": 0}));
    let resp = send(
        &h.app,
        bearer_req("GET", "/api/v1/files/count", &carol, None),
    )
    .await;
    assert_eq!(body_json(resp).await, 0);
    let resp = send(
        &h.app,
        bearer_req("GET", "/api/v1/files/search?filename=*.txt", &carol, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);

    // Dedup is per-user: Carol uploading the same bytes gets her own row.
    let c_file = upload(
        &h,
        &carol,
        "/api/v1/files/?process=false",
        "secret.txt",
        b"bob",
    )
    .await;
    assert_ne!(c_file["id"].as_str().unwrap(), id);
}

#[tokio::test]
async fn flow_admin_bypass_and_delete_all() {
    let h = files_harness();
    let admin = user_token(&h, "a@test.local").await;
    let bob = user_token(&h, "b@test.local").await;
    let id = upload(&h, &bob, "/api/v1/files/?process=false", "bob.txt", b"bob").await["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Admin reads and writes Bob's file; Bob cannot delete everything.
    let resp = send(
        &h.app,
        bearer_req("GET", &format!("/api/v1/files/{id}"), &admin, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let resp = send(
        &h.app,
        bearer_req(
            "POST",
            &format!("/api/v1/files/{id}/rename"),
            &admin,
            Some(json!({"filename": "admin-renamed.txt"})),
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let resp = send(
        &h.app,
        bearer_req("GET", "/api/v1/files/count", &admin, None),
    )
    .await;
    assert_eq!(body_json(resp).await, 1);

    let resp = send(
        &h.app,
        bearer_req("DELETE", "/api/v1/files/all", &bob, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    let resp = send(
        &h.app,
        bearer_req("DELETE", "/api/v1/files/all", &admin, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        body_json(resp).await,
        json!({"message": "All files deleted successfully"})
    );
    let resp = send(&h.app, bearer_req("GET", "/api/v1/files/", &bob, None)).await;
    assert_eq!(body_json(resp).await["total"], 0);
}

#[tokio::test]
async fn flow_stubs_and_auth_required() {
    let h = files_harness();
    let token = user_token(&h, "a@test.local").await;
    let id = upload(&h, &token, "/api/v1/files/?process=false", "a.txt", b"x").await["id"]
        .as_str()
        .unwrap()
        .to_string();

    for (method, uri, body) in [
        ("GET", format!("/api/v1/files/{id}/content"), None),
        ("GET", format!("/api/v1/files/{id}/content/html"), None),
        ("GET", format!("/api/v1/files/{id}/content/a.txt"), None),
        ("GET", format!("/api/v1/files/{id}/data/content"), None),
        (
            "POST",
            format!("/api/v1/files/{id}/data/content/update"),
            Some(json!({"content": "x"})),
        ),
    ] {
        let resp = send(&h.app, bearer_req(method, &uri, &token, body.clone())).await;
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR, "{uri}");
        assert_eq!(body_json(resp).await, json!({"error": "internal error"}));
    }

    for (method, uri) in [
        ("GET", "/api/v1/files/".to_string()),
        ("GET", "/api/v1/files/count".to_string()),
        ("DELETE", "/api/v1/files/all".to_string()),
        ("GET", format!("/api/v1/files/{id}")),
    ] {
        let req = Request::builder()
            .method(method)
            .uri(&uri)
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            send(&h.app, req).await.status(),
            StatusCode::UNAUTHORIZED,
            "{uri}"
        );
    }
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/files/")
        .header(
            CONTENT_TYPE,
            format!("multipart/form-data; boundary={BOUNDARY}"),
        )
        .body(Body::from(multipart_body("a.txt", b"x", None)))
        .unwrap();
    assert_eq!(send(&h.app, req).await.status(), StatusCode::UNAUTHORIZED);
}
