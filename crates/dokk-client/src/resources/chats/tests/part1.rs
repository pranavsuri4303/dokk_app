#[cfg(test)]
use super::super::*;
use super::{CHAT_UUID, FOLDER_UUID};
use crate::auth::AuthSource;
use crate::error::DokkClientError;
use crate::mock::MockTransport;
use crate::transport::HttpMethod;
use serde_json::json;

// ------------------------------------------------------------------
// Existing tests — kept exactly as they were
// ------------------------------------------------------------------

#[tokio::test]
async fn chats_list_models_vendor_chat_title_id_response() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        CHATS_PATH,
        200,
        json!([
            {
                "id": CHAT_UUID,
                "title": "A",
                "updated_at": 1_717_000_000_i64,
                "created_at": 1_716_000_000_i64,
                "last_read_at": null,
                "snippet": "hello",
                "active": false,
                "pending_approval": false,
                "archived": false
            }
        ]),
    );
    let chats = ChatsResource::new(mock, AuthSource::Anonymous)
        .list()
        .await
        .unwrap();
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].id, CHAT_UUID);
    assert_eq!(chats[0].updated_at, 1_717_000_000);
    assert_eq!(chats[0].created_at, 1_716_000_000);
    assert_eq!(chats[0].snippet.as_deref(), Some("hello"));
    assert!(!chats[0].archived);
}

#[tokio::test]
async fn chats_list_ignores_invented_updated_at_alias_and_model() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        CHATS_PATH,
        200,
        json!([
            { "id": CHAT_UUID, "title": "B", "updatedAt": 123, "model": "qwen" }
        ]),
    );
    let chats = ChatsResource::new(mock, AuthSource::Anonymous)
        .list()
        .await
        .unwrap();
    // Camel-case alias is not part of the vendor model and is ignored.
    assert_eq!(chats[0].updated_at, 0);
}

#[tokio::test]
async fn chats_list_page_uses_vendor_query_params() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/chats/?page=2&limit=60",
        200,
        json!([]),
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let chats = resource.list_page(Some(2), Some(60)).await.unwrap();
    assert_eq!(chats.len(), 0);
    assert_eq!(
        mock.last_body().unwrap().0,
        "/api/v1/chats/?page=2&limit=60"
    );
    assert!(matches!(
        resource.list_page(Some(0), None).await,
        Err(DokkClientError::InvalidInput(_))
    ));
    assert!(matches!(
        resource.list_page(None, Some(61)).await,
        Err(DokkClientError::InvalidInput(_))
    ));
}

#[tokio::test]
async fn chats_get_returns_full_dag_and_validates_uuid() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/chats/{CHAT_UUID}"),
        200,
        json!({
            "id": CHAT_UUID,
            "user_id": "u-1",
            "title": "Demo",
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_000_001_i64,
            "chat": {
                "history": {
                    "currentId": "m2",
                    "messages": {
                        "m1": { "id": "m1", "parentId": null, "childrenIds": ["m2"],
                                "role": "user", "content": "hi", "timestamp": 100 },
                        "m2": { "id": "m2", "parentId": "m1", "childrenIds": [],
                                "role": "assistant", "content": "hello", "timestamp": 101,
                                "model": "deepseek-v4-pro" }
                    }
                }
            }
        }),
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let doc = resource.get(CHAT_UUID).await.unwrap();
    let flat = crate::chats::flatten_thread(doc.history().unwrap()).unwrap();
    assert_eq!(flat.len(), 2);
    assert_eq!(flat[1].model.as_deref(), Some("deepseek-v4-pro"));
    assert_eq!(doc.updated_at, 1_717_000_001);
    assert_eq!(doc.created_at, 1_717_000_000);
    // invalid uuid never touches the transport
    let err = resource.get("c1").await.unwrap_err();
    assert!(matches!(err, DokkClientError::InvalidInput(_)));
    assert_eq!(mock.call_count(), 1);
}

// ------------------------------------------------------------------
// New wire-shape tests — every endpoint
// ------------------------------------------------------------------

// --- list_with_params ---

#[tokio::test]
async fn list_with_all_params_sends_every_vendor_query_param() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/chats/?page=1&limit=10&include_pinned=true&include_folders=true&sort_by=title&sort_dir=asc&status=archived",
        200,
        json!([]),
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let chats = resource
        .list_with_params(
            Some(1),
            Some(10),
            Some(true),
            Some(true),
            Some("title"),
            Some(SortDir::Asc),
            Some(ChatStatus::Archived),
        )
        .await
        .unwrap();
    assert_eq!(chats.len(), 0);
    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/chats/");
    let query_keys: Vec<&str> = calls[0].query.iter().map(|(k, _)| k.as_str()).collect();
    assert!(query_keys.contains(&"page"));
    assert!(query_keys.contains(&"limit"));
    assert!(query_keys.contains(&"include_pinned"));
    assert!(query_keys.contains(&"include_folders"));
    assert!(query_keys.contains(&"sort_by"));
    assert!(query_keys.contains(&"sort_dir"));
    assert!(query_keys.contains(&"status"));
}

#[tokio::test]
async fn list_with_false_booleans_not_sent() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/chats/?page=1&limit=5&status=all",
        200,
        json!([]),
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let _ = resource
        .list_with_params(
            Some(1),
            Some(5),
            Some(false),
            Some(false),
            None,
            None,
            Some(ChatStatus::All),
        )
        .await
        .unwrap();
    let calls = mock.calls();
    let query_keys: Vec<&str> = calls[0].query.iter().map(|(k, _)| k.as_str()).collect();
    assert!(!query_keys.contains(&"include_pinned"));
    assert!(!query_keys.contains(&"include_folders"));
}

// --- Pinned list ---

#[tokio::test]
async fn pinned_list_sends_get_with_no_query_params() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/chats/pinned",
        200,
        json!([
            {
                "id": CHAT_UUID,
                "title": "Pinned Chat",
                "updated_at": 1_717_000_000_i64,
                "created_at": 1_716_000_000_i64,
                "last_read_at": null,
                "snippet": null,
                "active": false,
                "pending_approval": false,
                "archived": false
            }
        ]),
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let pinned = resource.list_pinned().await.unwrap();
    assert_eq!(pinned.len(), 1);
    assert_eq!(pinned[0].title, "Pinned Chat");
    assert!(pinned[0].snippet.is_none());
    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/chats/pinned");
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

// --- Create ---

#[tokio::test]
async fn create_sends_post_to_new_with_chat_form() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/chats/new",
        200,
        json!({
            "id": CHAT_UUID,
            "user_id": "u-1",
            "title": "New Chat",
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_000_001_i64,
            "chat": {
                "title": "New Chat",
                "timestamp": 1_717_000_000_123_i64,
                "history": { "currentId": null, "messages": {} }
            },
            "archived": false
        }),
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let chat = resource
        .create(&ChatForm {
            chat: json!({"title": "New Chat"}),
            variables: None,
            folder_id: None,
            task_id: None,
        })
        .await
        .unwrap();
    assert_eq!(chat.id, CHAT_UUID);
    assert_eq!(chat.created_at, 1_717_000_000);
    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, "/api/v1/chats/new");
    assert_eq!(calls[0].body_kind, crate::mock::BodyKind::Json);
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["chat"]["title"], "New Chat");
}

#[tokio::test]
async fn create_with_folder_and_task_sends_them() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        "/api/v1/chats/new",
        200,
        json!({
            "id": CHAT_UUID,
            "title": "In Folder",
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_000_001_i64,
            "archived": false
        }),
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let _ = resource
        .create(&ChatForm {
            chat: json!({"title": "In Folder"}),
            variables: None,
            folder_id: Some(FOLDER_UUID.into()),
            task_id: Some("task-1".into()),
        })
        .await
        .unwrap();
    let calls = mock.calls();
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["folder_id"], FOLDER_UUID);
    assert_eq!(body["task_id"], "task-1");
}

// --- Update ---

#[tokio::test]
async fn update_sends_post_to_chat_id_with_chat_form() {
    let mock = std::sync::Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/chats/{CHAT_UUID}"),
        200,
        json!({
            "id": CHAT_UUID,
            "title": "Updated",
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_100_000_i64,
            "chat": {
                "title": "Updated",
                "history": { "currentId": null, "messages": {} }
            },
            "archived": false
        }),
    );
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let doc = resource
        .update(
            CHAT_UUID,
            &ChatForm {
                chat: json!({"title": "Updated", "history": {"currentId": null, "messages": {}}}),
                variables: None,
                folder_id: None,
                task_id: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(doc.title.as_deref(), Some("Updated"));
    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, format!("/api/v1/chats/{CHAT_UUID}"));
    assert_eq!(calls[0].body_kind, crate::mock::BodyKind::Json);
}

#[tokio::test]
async fn update_rejects_non_uuid() {
    let mock = std::sync::Arc::new(MockTransport::new());
    let resource = ChatsResource::new(mock.clone(), AuthSource::Anonymous);
    let err = resource
        .update(
            "bad",
            &ChatForm {
                chat: json!({}),
                variables: None,
                folder_id: None,
                task_id: None,
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, DokkClientError::InvalidInput(_)));
    assert_eq!(mock.call_count(), 0);
}
