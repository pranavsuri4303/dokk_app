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
        "content": "Say hello.",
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

fn history_json() -> serde_json::Value {
    json!({
        "id": HISTORY_UUID,
        "prompt_id": PROMPT_UUID,
        "parent_id": null,
        "snapshot": {"name": "Greeter", "content": "Say hello.", "command": "/greet"},
        "user_id": USER_UUID,
        "commit_message": "Initial version",
        "created_at": 1_717_000_000_i64
    })
}

// --- toggle ---

#[tokio::test]
async fn prompts_toggle_post_no_body() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/prompts/id/{PROMPT_UUID}/toggle"),
        200,
        prompt_json(),
    );
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    let result = r.toggle(PROMPT_UUID).await.unwrap();
    assert_eq!(result.command, "/greet");
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/prompts/id/{PROMPT_UUID}/toggle")
    );
}

#[tokio::test]
async fn prompts_toggle_uuid_validation() {
    let mock = Arc::new(MockTransport::new());
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    assert!(r.toggle("not-a-uuid").await.is_err());
    assert_eq!(mock.call_count(), 0);
}

// --- delete ---

#[tokio::test]
async fn prompts_delete_sends_delete_method() {
    let mock = Arc::new(MockTransport::new());
    mock.canned_raw(
        HttpMethod::Delete,
        &format!("/api/v1/prompts/id/{PROMPT_UUID}/delete"),
        200,
        "true",
    );
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    let result = r.delete(PROMPT_UUID).await.unwrap();
    assert!(result);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Delete);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/prompts/id/{PROMPT_UUID}/delete")
    );
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
    assert_eq!(calls[0].body_kind, crate::mock::BodyKind::Empty);
}

#[tokio::test]
async fn prompts_delete_uuid_validation() {
    let mock = Arc::new(MockTransport::new());
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    assert!(r.delete("bad-uuid").await.is_err());
    assert_eq!(mock.call_count(), 0);
}

// --- list_history ---

#[tokio::test]
async fn prompts_list_history_no_page_no_query() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/prompts/id/{PROMPT_UUID}/history"),
        200,
        json!([{
            "id": HISTORY_UUID,
            "prompt_id": PROMPT_UUID,
            "parent_id": null,
            "snapshot": {},
            "user_id": USER_UUID,
            "commit_message": "v1",
            "created_at": 1_717_000_000_i64,
            "user": null
        }]),
    );
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    let items = r.list_history(PROMPT_UUID, None).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].entry.id, HISTORY_UUID);
    assert_eq!(items[0].entry.created_at, 1_717_000_000);
    assert_eq!(items[0].user, None);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/prompts/id/{PROMPT_UUID}/history")
    );
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

#[tokio::test]
async fn prompts_list_history_page_query_param() {
    let mock = Arc::new(MockTransport::new());
    // Mock path must include query string for route_matches to find it.
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/prompts/id/{PROMPT_UUID}/history?page=2"),
        200,
        json!([]),
    );
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    r.list_history(PROMPT_UUID, Some(2)).await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].query, vec![("page".to_string(), "2".to_string())]);
}

// --- get_history_entry ---

#[tokio::test]
async fn prompts_get_history_entry_correct_path_and_shape() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/prompts/id/{PROMPT_UUID}/history/{HISTORY_UUID}"),
        200,
        history_json(),
    );
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    let entry = r
        .get_history_entry(PROMPT_UUID, HISTORY_UUID)
        .await
        .unwrap();
    assert_eq!(entry.id, HISTORY_UUID);
    assert_eq!(entry.prompt_id, PROMPT_UUID);
    assert_eq!(entry.parent_id, None);
    assert_eq!(entry.commit_message.as_deref(), Some("Initial version"));
    assert_eq!(entry.created_at, 1_717_000_000);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/prompts/id/{PROMPT_UUID}/history/{HISTORY_UUID}")
    );
}

#[tokio::test]
async fn prompts_get_history_entry_uuid_validation_prompt() {
    let mock = Arc::new(MockTransport::new());
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    assert!(r.get_history_entry("bad-uuid", HISTORY_UUID).await.is_err());
    assert_eq!(mock.call_count(), 0);
}

#[tokio::test]
async fn prompts_get_history_entry_uuid_validation_history() {
    let mock = Arc::new(MockTransport::new());
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    assert!(r.get_history_entry(PROMPT_UUID, "bad-uuid").await.is_err());
    assert_eq!(mock.call_count(), 0);
}

// --- delete_history_entry ---

#[tokio::test]
async fn prompts_delete_history_entry_correct_path_and_method() {
    let mock = Arc::new(MockTransport::new());
    mock.canned_raw(
        HttpMethod::Delete,
        &format!("/api/v1/prompts/id/{PROMPT_UUID}/history/{HISTORY_UUID}"),
        200,
        "true",
    );
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    let result = r
        .delete_history_entry(PROMPT_UUID, HISTORY_UUID)
        .await
        .unwrap();
    assert!(result);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Delete);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/prompts/id/{PROMPT_UUID}/history/{HISTORY_UUID}")
    );
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
    assert_eq!(calls[0].body_kind, crate::mock::BodyKind::Empty);
}

#[tokio::test]
async fn prompts_delete_history_entry_uuid_validation() {
    let mock = Arc::new(MockTransport::new());
    let r = PromptsResource::new(mock.clone(), AuthSource::Anonymous);
    assert!(r.delete_history_entry("bad", HISTORY_UUID).await.is_err());
    assert!(r.delete_history_entry(PROMPT_UUID, "bad").await.is_err());
    assert_eq!(mock.call_count(), 0);
}
