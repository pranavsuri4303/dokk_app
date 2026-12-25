#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::assert_is_empty
)]
//! Handler contract + flow integration tests for the MCP tool-server CRUD
//! routes (docs/api/domains/tools.json) via `tower::ServiceExt::oneshot`.
use axum::http::StatusCode;
use axum::Router;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;

use crate::auth::flow_tests::{bearer_req, body_json, harness, json_req, send, signin, signup};

const SERVERS: &str = "/api/v1/tools/servers";

async fn create_user_and_token(app: &Router, email: &str) -> String {
    signup(app, email).await;
    let (_, body, _) = signin(app, email, "testpass123").await;
    body["token"].as_str().unwrap().to_string()
}

async fn create_server(app: &Router, token: &str, name: &str, url: &str) -> Value {
    let resp = send(
        app,
        bearer_req(
            "POST",
            SERVERS,
            token,
            Some(json!({"name": name, "url": url, "config": {"type": "mcp", "auth_type": "none"}})),
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    body_json(resp).await
}

fn assert_rfc3339(value: &Value) {
    let ts = value.as_str().expect("timestamp must be a string");
    assert!(ts.contains('T'), "timestamp must be RFC3339: {ts}");
    assert!(
        ts.contains('Z') || ts.contains('+'),
        "timestamp must carry a zone: {ts}"
    );
    chrono::DateTime::parse_from_rfc3339(ts).expect("timestamp must parse as RFC3339");
}

#[tokio::test]
async fn contract_create_and_get_response_shape() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;
    let resp = send(
        &h.app,
        bearer_req(
            "POST",
            SERVERS,
            &token,
            Some(json!({"name": "Docs MCP", "url": "https://mcp.example.test/sse"})),
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let created = body_json(resp).await;

    let mut keys: Vec<_> = created.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "config",
            "created_at",
            "id",
            "name",
            "updated_at",
            "url",
            "user_id"
        ]
    );
    assert!(uuid::Uuid::parse_str(created["id"].as_str().unwrap()).is_ok());
    assert!(uuid::Uuid::parse_str(created["user_id"].as_str().unwrap()).is_ok());
    assert_eq!(created["name"], "Docs MCP");
    assert_eq!(created["url"], "https://mcp.example.test/sse");
    assert!(created["config"].is_null());
    assert_rfc3339(&created["created_at"]);
    assert_rfc3339(&created["updated_at"]);

    let id = created["id"].as_str().unwrap();
    let got = body_json(
        send(
            &h.app,
            bearer_req("GET", &format!("{SERVERS}/{id}"), &token, None),
        )
        .await,
    )
    .await;
    assert_eq!(got, created);
}

#[tokio::test]
async fn contract_list_returns_bare_array() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;
    let resp = send(&h.app, bearer_req("GET", SERVERS, &token, None)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await, json!([]));
}

#[tokio::test]
async fn contract_validation_and_body_errors() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;

    for body in [
        json!({"name": "   ", "url": "https://mcp.example.test"}),
        json!({"name": "Docs", "url": "  "}),
    ] {
        let resp = send(&h.app, bearer_req("POST", SERVERS, &token, Some(body))).await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    // Missing required field: axum Json data rejection.
    let missing = send(
        &h.app,
        bearer_req(
            "POST",
            SERVERS,
            &token,
            Some(json!({"url": "https://x.test"})),
        ),
    )
    .await;
    assert_eq!(missing.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn flow_create_list_update_delete() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;

    let created = create_server(&h.app, &token, "Docs MCP", "https://mcp.example.test/sse").await;
    let id = created["id"].as_str().unwrap().to_string();
    assert_eq!(
        created["config"],
        json!({"type": "mcp", "auth_type": "none"})
    );

    let list = body_json(send(&h.app, bearer_req("GET", SERVERS, &token, None)).await).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["id"], id);

    let updated = body_json(
        send(
            &h.app,
            bearer_req(
                "POST",
                &format!("{SERVERS}/{id}/update"),
                &token,
                Some(json!({"name": "Renamed MCP"})),
            ),
        )
        .await,
    )
    .await;
    assert_eq!(updated["name"], "Renamed MCP");
    assert_eq!(updated["url"], "https://mcp.example.test/sse");
    assert_eq!(updated["config"], created["config"]);
    assert_eq!(updated["created_at"], created["created_at"]);

    let updated = body_json(
        send(
            &h.app,
            bearer_req(
                "POST",
                &format!("{SERVERS}/{id}/update"),
                &token,
                Some(json!({"url": "https://mcp.example.test/v2", "config": {"enable": true}})),
            ),
        )
        .await,
    )
    .await;
    assert_eq!(updated["name"], "Renamed MCP");
    assert_eq!(updated["url"], "https://mcp.example.test/v2");
    assert_eq!(updated["config"], json!({"enable": true}));

    let del = send(
        &h.app,
        bearer_req("DELETE", &format!("{SERVERS}/{id}"), &token, None),
    )
    .await;
    assert_eq!(del.status(), StatusCode::OK);
    assert_eq!(body_json(del).await, json!(true));

    let gone = send(
        &h.app,
        bearer_req("GET", &format!("{SERVERS}/{id}"), &token, None),
    )
    .await;
    assert_eq!(gone.status(), StatusCode::NOT_FOUND);
    let list = body_json(send(&h.app, bearer_req("GET", SERVERS, &token, None)).await).await;
    assert!(list.as_array().unwrap().is_empty());
}

#[tokio::test]
async fn flow_update_empty_patch_and_validation() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;
    let created = create_server(&h.app, &token, "Docs MCP", "https://mcp.example.test/sse").await;
    let id = created["id"].as_str().unwrap();

    let same = body_json(
        send(
            &h.app,
            bearer_req(
                "POST",
                &format!("{SERVERS}/{id}/update"),
                &token,
                Some(json!({})),
            ),
        )
        .await,
    )
    .await;
    assert_eq!(same["name"], created["name"]);
    assert_eq!(same["url"], created["url"]);
    assert_eq!(same["config"], created["config"]);

    for body in [json!({"name": "  "}), json!({"url": ""})] {
        let resp = send(
            &h.app,
            bearer_req(
                "POST",
                &format!("{SERVERS}/{id}/update"),
                &token,
                Some(body),
            ),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    let after = body_json(
        send(
            &h.app,
            bearer_req("GET", &format!("{SERVERS}/{id}"), &token, None),
        )
        .await,
    )
    .await;
    assert_eq!(after["name"], created["name"]);
    assert_eq!(after["url"], created["url"]);
}

#[tokio::test]
async fn contract_invalid_uuid_path_rejected() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;
    let resp = send(
        &h.app,
        bearer_req("GET", &format!("{SERVERS}/not-a-uuid"), &token, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn flow_unknown_id_is_404() {
    let h = harness();
    let token = create_user_and_token(&h.app, "a@test.local").await;
    let id = uuid::Uuid::now_v7();
    for (method, uri, body) in [
        ("GET", format!("{SERVERS}/{id}"), None),
        ("DELETE", format!("{SERVERS}/{id}"), None),
        (
            "POST",
            format!("{SERVERS}/{id}/update"),
            Some(json!({"name": "Nope"})),
        ),
    ] {
        let resp = send(&h.app, bearer_req(method, &uri, &token, body)).await;
        assert_eq!(resp.status(), StatusCode::NOT_FOUND, "{method} {uri}");
    }
}

#[tokio::test]
async fn flow_cross_user_ownership_isolation() {
    let h = harness();
    let token_a = create_user_and_token(&h.app, "a@test.local").await;
    h.signup_enabled.store(true, Ordering::SeqCst);
    let token_b = create_user_and_token(&h.app, "b@test.local").await;

    let a_server = create_server(&h.app, &token_a, "A MCP", "https://a.example.test").await;
    let a_id = a_server["id"].as_str().unwrap();

    let list_b = body_json(send(&h.app, bearer_req("GET", SERVERS, &token_b, None)).await).await;
    assert!(list_b.as_array().unwrap().is_empty());

    let get_b = send(
        &h.app,
        bearer_req("GET", &format!("{SERVERS}/{a_id}"), &token_b, None),
    )
    .await;
    assert_eq!(get_b.status(), StatusCode::NOT_FOUND);

    let upd_b = send(
        &h.app,
        bearer_req(
            "POST",
            &format!("{SERVERS}/{a_id}/update"),
            &token_b,
            Some(json!({"name": "Hijacked"})),
        ),
    )
    .await;
    assert_eq!(upd_b.status(), StatusCode::NOT_FOUND);

    let del_b = send(
        &h.app,
        bearer_req("DELETE", &format!("{SERVERS}/{a_id}"), &token_b, None),
    )
    .await;
    assert_eq!(del_b.status(), StatusCode::NOT_FOUND);

    // Owner's row is intact and editable.
    let list_a = body_json(send(&h.app, bearer_req("GET", SERVERS, &token_a, None)).await).await;
    assert_eq!(list_a.as_array().unwrap().len(), 1);
    assert_eq!(list_a[0]["name"], "A MCP");
    let upd_a = send(
        &h.app,
        bearer_req(
            "POST",
            &format!("{SERVERS}/{a_id}/update"),
            &token_a,
            Some(json!({"name": "A MCP v2"})),
        ),
    )
    .await;
    assert_eq!(upd_a.status(), StatusCode::OK);

    // B's own server is invisible to A.
    let _ = create_server(&h.app, &token_b, "B MCP", "https://b.example.test").await;
    let list_a = body_json(send(&h.app, bearer_req("GET", SERVERS, &token_a, None)).await).await;
    assert_eq!(list_a.as_array().unwrap().len(), 1);
    assert_eq!(list_a[0]["name"], "A MCP v2");
    let list_b = body_json(send(&h.app, bearer_req("GET", SERVERS, &token_b, None)).await).await;
    assert_eq!(list_b.as_array().unwrap().len(), 1);
    assert_eq!(list_b[0]["name"], "B MCP");
}

#[tokio::test]
async fn flow_routes_require_auth() {
    let h = harness();
    let id = uuid::Uuid::now_v7();
    let requests = [
        json_req("GET", SERVERS, json!({})),
        json_req(
            "POST",
            SERVERS,
            json!({"name": "X", "url": "https://x.test"}),
        ),
        json_req("GET", &format!("{SERVERS}/{id}"), json!({})),
        json_req(
            "POST",
            &format!("{SERVERS}/{id}/update"),
            json!({"name": "X"}),
        ),
        json_req("DELETE", &format!("{SERVERS}/{id}"), json!({})),
    ];
    for req in requests {
        let resp = send(&h.app, req).await;
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    }
}
