#[cfg(test)]
use super::super::*;
use super::{HISTORY_UUID, PROMPT_UUID, USER_UUID};
use crate::auth::AuthSource;
use crate::mock::MockTransport;
use crate::transport::HttpMethod;
use serde_json::json;
use std::sync::Arc;

fn prompt_json() -> serde_json::Value {
    json!({
        "id": PROMPT_UUID,
        "command": "/greet",
        "user_id": USER_UUID,
        "name": "Greeter",
        "content": "Say hello to {{name}}.",
        "data": {},
        "meta": {},
        "tags": [],
        "is_active": true,
        "version_id": HISTORY_UUID,
        "created_at": 1_717_000_000_i64,
        "updated_at": 1_717_000_001_i64,
        "access_grants": []
    })
}

// --- list ---

#[tokio::test]
async fn prompts_list_get_trailing_slash_no_params() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/prompts/",
        200,
        json!([prompt_json()]),
    );
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    let items = r.list().await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].command, "/greet");
    assert_eq!(items[0].created_at, Some(1_717_000_000));
    assert_eq!(items[0].updated_at, Some(1_717_000_001));
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/prompts/");
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

// --- create ---

#[tokio::test]
async fn prompts_create_post_body_fields() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/prompts/create",
        200,
        prompt_json(),
    );
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    let form = PromptForm {
        command: "/greet".into(),
        name: "Greeter".into(),
        content: "Say hello.".into(),
        data: None,
        meta: None,
        tags: None,
        access_grants: None,
        version_id: None,
        commit_message: Some("Initial".into()),
        is_production: None,
    };
    let result = r.create(form).await.unwrap();
    assert_eq!(result.command, "/greet");
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, "/api/v1/prompts/create");
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["command"], "/greet");
    assert_eq!(body["name"], "Greeter");
    assert_eq!(body["commit_message"], "Initial");
    // skip_serializing_if means optional-None fields are absent
    assert!(body.get("data").is_none());
}

// --- get ---

#[tokio::test]
async fn prompts_get_path_uuid_validation() {
    let mock = Arc::new(MockTransport::new());
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    assert!(r.get("not-a-uuid").await.is_err());
    assert_eq!(mock.call_count(), 0);
}

#[tokio::test]
async fn prompts_get_returns_access_response() {
    let mock = Arc::new(MockTransport::new());
    let mut body = prompt_json();
    body["user"] = json!(null);
    body["write_access"] = json!(true);
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/prompts/id/{PROMPT_UUID}"),
        200,
        body,
    );
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    let result = r.get(PROMPT_UUID).await.unwrap();
    assert_eq!(result.prompt.command, "/greet");
    assert_eq!(result.write_access, Some(true));
    assert_eq!(result.user, None);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, format!("/api/v1/prompts/id/{PROMPT_UUID}"));
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

// --- update ---

#[tokio::test]
async fn prompts_update_post_to_correct_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/prompts/id/{PROMPT_UUID}/update"),
        200,
        prompt_json(),
    );
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    let form = PromptForm {
        command: "/greet".into(),
        name: "Greeter v2".into(),
        content: "Say hello again.".into(),
        data: None,
        meta: None,
        tags: None,
        access_grants: None,
        version_id: None,
        commit_message: None,
        is_production: Some(true),
    };
    let result = r.update(PROMPT_UUID, form).await.unwrap();
    assert_eq!(result.name, "Greeter");
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/prompts/id/{PROMPT_UUID}/update")
    );
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["name"], "Greeter v2");
    assert_eq!(body["is_production"], true);
}

#[tokio::test]
async fn prompts_update_uuid_validation() {
    let mock = Arc::new(MockTransport::new());
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    let form = PromptForm {
        command: "/x".into(),
        name: "X".into(),
        content: "x".into(),
        data: None,
        meta: None,
        tags: None,
        access_grants: None,
        version_id: None,
        commit_message: None,
        is_production: None,
    };
    assert!(r.update("bad-id", form).await.is_err());
    assert_eq!(mock.call_count(), 0);
}

// --- update_meta ---

#[tokio::test]
async fn prompts_update_meta_post_body_fields() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/prompts/id/{PROMPT_UUID}/update/meta"),
        200,
        prompt_json(),
    );
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    let form = PromptMetaForm {
        name: "Renamed".into(),
        command: "/renamed".into(),
        tags: None,
    };
    let _ = r.update_meta(PROMPT_UUID, form).await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/prompts/id/{PROMPT_UUID}/update/meta")
    );
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["name"], "Renamed");
    assert_eq!(body["command"], "/renamed");
    assert!(body.get("tags").is_none());
}

// --- set_version ---

#[tokio::test]
async fn prompts_set_version_body_has_version_id() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/prompts/id/{PROMPT_UUID}/update/version"),
        200,
        prompt_json(),
    );
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    let _ = r.set_version(PROMPT_UUID, HISTORY_UUID).await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/prompts/id/{PROMPT_UUID}/update/version")
    );
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["version_id"], HISTORY_UUID);
}
