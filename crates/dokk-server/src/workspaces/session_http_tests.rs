//! Workspace session-account HTTP flow tests (mock stores; no network).
#![allow(missing_docs, clippy::assert_is_empty, clippy::too_many_lines)]

use axum::http::StatusCode;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::auth::flow_tests::{api_key, bearer_req, body_json, harness, json_req, send, Harness};

fn session_ids(value: &Value) -> Vec<String> {
    value["sessionIds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

fn listed_session_ids(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["sessionId"].as_str().unwrap().to_string())
        .collect()
}

async fn create_workspace_id(h: &Harness, key: &str, path: &str) -> String {
    let resp = send(
        &h.app,
        bearer_req(
            "POST",
            "/api/v1/workspaces",
            key,
            Some(json!({"path": path})),
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    body_json(resp).await["workspace"]["id"]
        .as_str()
        .unwrap()
        .to_string()
}

async fn create_chat_id(h: &Harness, key: &str, title: &str) -> String {
    let resp = send(
        &h.app,
        bearer_req(
            "POST",
            "/api/v1/chats/new",
            key,
            Some(json!({"chat": {"title": title}})),
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    body_json(resp).await["id"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn http_workspace_session_attach_list_detach_flow_and_negative_ownership() {
    let h = harness();
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    let owner_key = api_key(&h, owner).await;
    let other_key = api_key(&h, other).await;

    let w1 = create_workspace_id(&h, &owner_key, "/workspace/one").await;
    let w2 = create_workspace_id(&h, &owner_key, "/workspace/two").await;
    let resources = send(
        &h.app,
        bearer_req(
            "PUT",
            &format!("/api/v1/workspaces/{w2}/resources"),
            &owner_key,
            Some(json!({"resources": [
                {"kind": "dir", "path": "/workspace/two"},
                {"kind": "dir", "path": "/workspace/two-extra"},
                {"kind": "dir", "path": "/workspace/two/inside"},
                {"kind": "dir", "path": "/workspace/two-extra/nested"}
            ]})),
        ),
    )
    .await;
    assert_eq!(resources.status(), StatusCode::OK);

    let s1 = create_chat_id(&h, &owner_key, "first").await;
    let s2 = create_chat_id(&h, &owner_key, "second").await;
    let foreign = create_chat_id(&h, &other_key, "foreign").await;
    let attach = |ws: &str, session: &str| format!("/api/v1/workspaces/{ws}/sessions/{session}");
    let list = |ws: &str| format!("/api/v1/workspaces/{ws}/sessions");

    // Missing bearer credentials are rejected before any lookup.
    let resp = send(&h.app, json_req("GET", &list(&w1), json!({}))).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    let resp = send(&h.app, json_req("PUT", &attach(&w1, &s1), json!({}))).await;
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // Attach prepends and answers with the session's environment read model.
    let resp = send(
        &h.app,
        bearer_req("PUT", &attach(&w1, &s1), &owner_key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    let mut keys: Vec<&str> = body
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![
            "createdAt",
            "directories",
            "environmentId",
            "mainDirectory",
            "sessionId"
        ]
    );
    assert_eq!(body["sessionId"], json!(s1));
    assert_eq!(body["environmentId"], json!(w1));
    assert_eq!(body["mainDirectory"], "/workspace/one");
    assert_eq!(body["directories"], json!([]));
    assert!(body["createdAt"].as_i64().is_some_and(|ms| ms > 0));

    let resp = send(
        &h.app,
        bearer_req("PUT", &attach(&w1, &s2), &owner_key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);

    let resp = send(&h.app, bearer_req("GET", &list(&w1), &owner_key, None)).await;
    assert_eq!(resp.status(), StatusCode::OK);
    let listed = body_json(resp).await;
    assert_eq!(listed_session_ids(&listed), vec![s2.clone(), s1.clone()]);
    assert_eq!(
        listed[0]["directories"],
        json!([]),
        "one-directory environment has no other directories"
    );

    let resp = send(
        &h.app,
        bearer_req("GET", &format!("/api/v1/workspaces/{w1}"), &owner_key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        session_ids(&body_json(resp).await),
        vec![s2.clone(), s1.clone()]
    );
    let resp = send(
        &h.app,
        bearer_req("GET", "/api/v1/workspaces", &owner_key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let workspaces = body_json(resp).await;
    let found = workspaces
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["id"] == json!(w1))
        .unwrap();
    assert_eq!(session_ids(found), vec![s2.clone(), s1.clone()]);

    // Re-attaching to the same workspace is idempotent and keeps the order.
    let resp = send(
        &h.app,
        bearer_req("PUT", &attach(&w1, &s1), &owner_key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let resp = send(&h.app, bearer_req("GET", &list(&w1), &owner_key, None)).await;
    assert_eq!(
        listed_session_ids(&body_json(resp).await),
        vec![s2.clone(), s1.clone()]
    );

    // A session accounted by another workspace conflicts without writing.
    let resp = send(
        &h.app,
        bearer_req("PUT", &attach(&w2, &s1), &owner_key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::CONFLICT);
    let resp = send(&h.app, bearer_req("GET", &list(&w2), &owner_key, None)).await;
    assert_eq!(body_json(resp).await, json!([]));

    // Ownership and input negatives: foreign session, foreign workspace, missing ids, bad uuid.
    for (key, ws, session) in [
        (owner_key.as_str(), w1.as_str(), foreign.as_str()),
        (owner_key.as_str(), w2.as_str(), foreign.as_str()),
        (other_key.as_str(), w1.as_str(), s2.as_str()),
        (
            owner_key.as_str(),
            w1.as_str(),
            "0190a000-0000-7000-8000-000000000000",
        ),
    ] {
        let resp = send(&h.app, bearer_req("PUT", &attach(ws, session), key, None)).await;
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }
    let missing_workspace = Uuid::now_v7().to_string();
    let resp = send(
        &h.app,
        bearer_req("PUT", &attach(&missing_workspace, &s1), &owner_key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    let resp = send(
        &h.app,
        bearer_req("DELETE", &attach(&w1, &foreign), &owner_key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    let resp = send(
        &h.app,
        bearer_req("DELETE", &attach(&missing_workspace, &s1), &owner_key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    let resp = send(
        &h.app,
        bearer_req(
            "PUT",
            "/api/v1/workspaces/not-a-uuid/sessions/x",
            &owner_key,
            None,
        ),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // The failed calls wrote nothing.
    let resp = send(&h.app, bearer_req("GET", &list(&w1), &owner_key, None)).await;
    assert_eq!(
        listed_session_ids(&body_json(resp).await),
        vec![s2.clone(), s1.clone()]
    );

    // Detach is idempotent and frees the session to be accounted by another workspace.
    let resp = send(
        &h.app,
        bearer_req("DELETE", &attach(&w1, &s1), &owner_key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await, json!(true));
    let resp = send(
        &h.app,
        bearer_req("DELETE", &attach(&w1, &s1), &owner_key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(body_json(resp).await, json!(false));
    let resp = send(&h.app, bearer_req("GET", &list(&w1), &owner_key, None)).await;
    assert_eq!(listed_session_ids(&body_json(resp).await), vec![s2.clone()]);
    let resp = send(
        &h.app,
        bearer_req("GET", &format!("/api/v1/workspaces/{w1}"), &owner_key, None),
    )
    .await;
    assert_eq!(session_ids(&body_json(resp).await), vec![s2.clone()]);

    let resp = send(
        &h.app,
        bearer_req("PUT", &attach(&w2, &s1), &owner_key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::OK);
    let body = body_json(resp).await;
    assert_eq!(body["mainDirectory"], "/workspace/two");
    assert_eq!(body["directories"], json!(["/workspace/two-extra"]));
    let resp = send(&h.app, bearer_req("GET", &list(&w2), &owner_key, None)).await;
    assert_eq!(listed_session_ids(&body_json(resp).await), vec![s1.clone()]);

    // A foreign caller cannot read or clear the account.
    let resp = send(&h.app, bearer_req("GET", &list(&w2), &other_key, None)).await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    let resp = send(
        &h.app,
        bearer_req("DELETE", &attach(&w2, &s1), &other_key, None),
    )
    .await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    let resp = send(&h.app, bearer_req("GET", &list(&w2), &owner_key, None)).await;
    assert_eq!(listed_session_ids(&body_json(resp).await), vec![s1.clone()]);
}
