#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use std::sync::atomic::Ordering;

use axum::http::StatusCode;
use axum::Router;
use serde_json::{json, Value};

use crate::auth::flow_tests::{bearer_req, body_json, harness, json_req, send, signin, signup};

async fn user_token(app: &Router, email: &str) -> String {
    signup(app, email).await;
    let (_, body, _) = signin(app, email, "testpass123").await;
    body["token"].as_str().unwrap().to_string()
}

async fn create_prompt(app: &Router, token: &str, command: &str, content: &str) -> Value {
    let req = bearer_req(
        "POST",
        "/api/v1/prompts/create",
        token,
        Some(json!({"command": command, "name": "Name", "content": content})),
    );
    let resp = send(app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    body_json(resp).await
}

async fn post(app: &Router, uri: &str, token: &str, body: Value) -> axum::response::Response {
    send(app, bearer_req("POST", uri, token, Some(body))).await
}

async fn history(app: &Router, token: &str, pid: &str) -> Vec<Value> {
    let req = bearer_req(
        "GET",
        &format!("/api/v1/prompts/id/{pid}/history"),
        token,
        None,
    );
    let resp = send(app, req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    body_json(resp).await.as_array().unwrap().clone()
}

#[tokio::test]
#[allow(clippy::too_many_lines)]
async fn flow_prompt_create_update_history_restore_delete() {
    let h = harness();
    let token = user_token(&h.app, "a@test.local").await;
    let created = create_prompt(&h.app, &token, "summarize", "v1 content").await;
    for key in [
        "id",
        "command",
        "user_id",
        "name",
        "content",
        "data",
        "meta",
        "tags",
        "is_active",
        "version_id",
        "created_at",
        "updated_at",
        "access_grants",
    ] {
        assert!(created.get(key).is_some(), "PromptModel missing {key}");
    }
    assert_eq!(created["command"], "summarize");
    assert_eq!(created["is_active"], true);
    assert_eq!(created["data"], json!({}));
    assert_eq!(created["access_grants"], json!([]));
    assert_eq!(created["tags"], json!([]));
    assert!(
        created["created_at"].is_i64(),
        "created_at must be unix seconds"
    );
    let pid = created["id"].as_str().unwrap().to_string();
    let v1 = created["version_id"].as_str().unwrap().to_string();

    let list =
        body_json(send(&h.app, bearer_req("GET", "/api/v1/prompts/", &token, None)).await).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    let got = body_json(
        send(
            &h.app,
            bearer_req("GET", &format!("/api/v1/prompts/id/{pid}"), &token, None),
        )
        .await,
    )
    .await;
    assert_eq!(got["content"], "v1 content");
    assert_eq!(got["write_access"], true);
    assert!(got.get("user").is_some());

    let resp = post(
        &h.app,
        &format!("/api/v1/prompts/id/{pid}/update"),
        &token,
        json!({"command": "summarize", "name": "Name", "content": "v2 content", "commit_message": "v2"}),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let updated = body_json(resp).await;
    assert_eq!(updated["content"], "v2 content");
    let v2 = updated["version_id"].as_str().unwrap().to_string();
    assert_ne!(v2, v1);

    let rows = history(&h.app, &token, &pid).await;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["id"], v2);
    assert_eq!(rows[0]["parent_id"], v1);
    assert_eq!(rows[0]["commit_message"], "v2");
    assert_eq!(rows[0]["snapshot"]["content"], "v2 content");
    assert!(rows[0]["created_at"].is_i64());
    assert!(rows[0].as_object().unwrap().contains_key("user"));
    assert_eq!(rows[1]["id"], v1);
    assert!(rows[1]["parent_id"].is_null());
    assert_eq!(rows[1]["commit_message"], "Initial version");

    let entry = body_json(
        send(
            &h.app,
            bearer_req(
                "GET",
                &format!("/api/v1/prompts/id/{pid}/history/{v1}"),
                &token,
                None,
            ),
        )
        .await,
    )
    .await;
    assert_eq!(entry["snapshot"]["content"], "v1 content");
    assert!(
        entry.get("user").is_none(),
        "PromptHistoryModel has no user"
    );

    let resp = post(
        &h.app,
        &format!("/api/v1/prompts/id/{pid}/update/version"),
        &token,
        json!({"version_id": v1}),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let restored = body_json(resp).await;
    assert_eq!(restored["content"], "v1 content");
    assert_eq!(restored["version_id"], v1);

    let del_active = send(
        &h.app,
        bearer_req(
            "DELETE",
            &format!("/api/v1/prompts/id/{pid}/history/{v1}"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(del_active.status(), StatusCode::BAD_REQUEST);
    let del_v2 = send(
        &h.app,
        bearer_req(
            "DELETE",
            &format!("/api/v1/prompts/id/{pid}/history/{v2}"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(del_v2.status(), StatusCode::OK);
    assert_eq!(body_json(del_v2).await, true);
    assert_eq!(history(&h.app, &token, &pid).await.len(), 1);

    let toggled = body_json(
        post(
            &h.app,
            &format!("/api/v1/prompts/id/{pid}/toggle"),
            &token,
            json!({}),
        )
        .await,
    )
    .await;
    assert_eq!(toggled["is_active"], false);
    let list =
        body_json(send(&h.app, bearer_req("GET", "/api/v1/prompts/", &token, None)).await).await;
    assert_eq!(
        list.as_array().unwrap().len(),
        0,
        "inactive prompt hidden from list"
    );

    let del = send(
        &h.app,
        bearer_req(
            "DELETE",
            &format!("/api/v1/prompts/id/{pid}/delete"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(del.status(), StatusCode::OK);
    assert_eq!(body_json(del).await, true);
    let gone = send(
        &h.app,
        bearer_req("GET", &format!("/api/v1/prompts/id/{pid}"), &token, None),
    )
    .await;
    assert_eq!(gone.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn prompt_command_conflict_per_user_and_meta_update() {
    let h = harness();
    let token_a = user_token(&h.app, "a@test.local").await;
    let p1 = create_prompt(&h.app, &token_a, "cmd-a", "a1").await;
    let p2 = create_prompt(&h.app, &token_a, "cmd-b", "b1").await;
    let p2_id = p2["id"].as_str().unwrap();

    let dup = post(
        &h.app,
        "/api/v1/prompts/create",
        &token_a,
        json!({"command": "cmd-a", "name": "N", "content": "dup"}),
    )
    .await;
    assert_eq!(dup.status(), StatusCode::CONFLICT);
    let rename = post(
        &h.app,
        &format!("/api/v1/prompts/id/{p2_id}/update"),
        &token_a,
        json!({"command": "cmd-a", "name": "Name", "content": "b1"}),
    )
    .await;
    assert_eq!(rename.status(), StatusCode::CONFLICT);

    let meta = post(
        &h.app,
        &format!("/api/v1/prompts/id/{p2_id}/update/meta"),
        &token_a,
        json!({"name": "B2", "command": "cmd-b2"}),
    )
    .await;
    assert_eq!(meta.status(), StatusCode::OK);
    let meta = body_json(meta).await;
    assert_eq!(meta["name"], "B2");
    assert_eq!(meta["command"], "cmd-b2");
    assert_eq!(meta["content"], "b1");
    assert_eq!(
        history(&h.app, &token_a, p2_id).await.len(),
        1,
        "meta update writes no history"
    );
    let meta_conflict = post(
        &h.app,
        &format!("/api/v1/prompts/id/{p2_id}/update/meta"),
        &token_a,
        json!({"name": "B2", "command": "cmd-a"}),
    )
    .await;
    assert_eq!(meta_conflict.status(), StatusCode::CONFLICT);

    let draft = post(
        &h.app,
        &format!("/api/v1/prompts/id/{p2_id}/update"),
        &token_a,
        json!({"command": "cmd-b2", "name": "Draft", "content": "draft", "is_production": false}),
    )
    .await;
    assert_eq!(draft.status(), StatusCode::OK);
    let draft = body_json(draft).await;
    assert_eq!(
        draft["content"], "b1",
        "is_production=false keeps live content"
    );
    assert_eq!(draft["version_id"], p2["version_id"]);
    assert_eq!(history(&h.app, &token_a, p2_id).await.len(), 2);

    h.signup_enabled.store(true, Ordering::SeqCst);
    let token_b = user_token(&h.app, "b@test.local").await;
    let other = create_prompt(&h.app, &token_b, "cmd-a", "b's own").await;
    assert_eq!(other["command"], "cmd-a", "commands are unique per user");
    assert_ne!(other["id"], p1["id"]);

    let empty = post(
        &h.app,
        "/api/v1/prompts/create",
        &token_a,
        json!({"command": "  ", "name": "N", "content": "c"}),
    )
    .await;
    assert_eq!(empty.status(), StatusCode::BAD_REQUEST);
    let tagged = post(
        &h.app,
        "/api/v1/prompts/create",
        &token_a,
        json!({"command": "tagged", "name": "N", "content": "c", "tags": ["x"]}),
    )
    .await;
    assert_eq!(tagged.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn prompt_cross_user_ownership_rejected() {
    let h = harness();
    let token_a = user_token(&h.app, "a@test.local").await;
    let created = create_prompt(&h.app, &token_a, "private", "secret").await;
    let pid = created["id"].as_str().unwrap().to_string();
    let vid = created["version_id"].as_str().unwrap().to_string();
    h.signup_enabled.store(true, Ordering::SeqCst);
    let token_b = user_token(&h.app, "b@test.local").await;

    let base = format!("/api/v1/prompts/id/{pid}");
    let hijack = json!({"command": "private", "name": "X", "content": "hijack"});
    let cases: [(&str, String, Option<Value>); 9] = [
        ("GET", base.clone(), None),
        ("POST", format!("{base}/update"), Some(hijack)),
        (
            "POST",
            format!("{base}/update/meta"),
            Some(json!({"name": "X", "command": "x"})),
        ),
        (
            "POST",
            format!("{base}/update/version"),
            Some(json!({"version_id": vid})),
        ),
        ("POST", format!("{base}/toggle"), Some(json!({}))),
        ("DELETE", format!("{base}/delete"), None),
        ("GET", format!("{base}/history"), None),
        ("GET", format!("{base}/history/{vid}"), None),
        ("DELETE", format!("{base}/history/{vid}"), None),
    ];
    for (method, uri, body) in &cases {
        let resp = send(&h.app, bearer_req(method, uri, &token_b, body.clone())).await;
        assert_eq!(resp.status(), StatusCode::NOT_FOUND, "{method} {uri}");
    }
    let list = body_json(
        send(
            &h.app,
            bearer_req("GET", "/api/v1/prompts/", &token_b, None),
        )
        .await,
    )
    .await;
    assert_eq!(list.as_array().unwrap().len(), 0);
    let still = body_json(send(&h.app, bearer_req("GET", &base, &token_a, None)).await).await;
    assert_eq!(still["content"], "secret");
}

#[tokio::test]
async fn prompt_history_version_scoping_and_paging() {
    let h = harness();
    let token = user_token(&h.app, "a@test.local").await;
    let p1 = create_prompt(&h.app, &token, "one", "one v1").await;
    let p2 = create_prompt(&h.app, &token, "two", "two v1").await;
    let p1_id = p1["id"].as_str().unwrap();
    let p2_id = p2["id"].as_str().unwrap();
    let p2_v1 = p2["version_id"].as_str().unwrap().to_string();

    let foreign = post(
        &h.app,
        &format!("/api/v1/prompts/id/{p1_id}/update/version"),
        &token,
        json!({"version_id": p2_v1}),
    )
    .await;
    assert_eq!(foreign.status(), StatusCode::BAD_REQUEST);
    let unknown = post(
        &h.app,
        &format!("/api/v1/prompts/id/{p1_id}/update/version"),
        &token,
        json!({"version_id": uuid::Uuid::now_v7().to_string()}),
    )
    .await;
    assert_eq!(unknown.status(), StatusCode::BAD_REQUEST);

    let foreign_get = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/prompts/id/{p1_id}/history/{p2_v1}"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(foreign_get.status(), StatusCode::NOT_FOUND);
    let foreign_del = send(
        &h.app,
        bearer_req(
            "DELETE",
            &format!("/api/v1/prompts/id/{p1_id}/history/{p2_v1}"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(foreign_del.status(), StatusCode::NOT_FOUND);

    let page1 = body_json(
        send(
            &h.app,
            bearer_req(
                "GET",
                &format!("/api/v1/prompts/id/{p1_id}/history?page=1"),
                &token,
                None,
            ),
        )
        .await,
    )
    .await;
    assert_eq!(
        page1.as_array().unwrap().len(),
        0,
        "page size 20: page 1 empty"
    );
    let p2_ok = send(
        &h.app,
        bearer_req("GET", &format!("/api/v1/prompts/id/{p2_id}"), &token, None),
    )
    .await;
    assert_eq!(p2_ok.status(), StatusCode::OK);
}

#[tokio::test]
async fn prompt_requires_auth_and_deferred_routes_stubbed() {
    let h = harness();
    let unauth = json_req("GET", "/api/v1/prompts/", json!({}));
    assert_eq!(
        send(&h.app, unauth).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let token = user_token(&h.app, "a@test.local").await;
    let created = create_prompt(&h.app, &token, "cmd", "c").await;
    let pid = created["id"].as_str().unwrap();

    for uri in [
        "/api/v1/prompts/list",
        "/api/v1/prompts/tags",
        "/api/v1/prompts/owners",
    ] {
        let resp = send(&h.app, bearer_req("GET", uri, &token, None)).await;
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR, "{uri}");
    }
    let access = post(
        &h.app,
        &format!("/api/v1/prompts/id/{pid}/access/update"),
        &token,
        json!({"access_grants": []}),
    )
    .await;
    assert_eq!(access.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let diff = send(
        &h.app,
        bearer_req(
            "GET",
            &format!("/api/v1/prompts/id/{pid}/history/diff?from_id=a&to_id=b"),
            &token,
            None,
        ),
    )
    .await;
    assert_eq!(diff.status(), StatusCode::INTERNAL_SERVER_ERROR);
}
