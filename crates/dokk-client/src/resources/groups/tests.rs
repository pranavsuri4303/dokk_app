use std::sync::Arc;

use serde_json::json;

use super::core::GroupsResource;
use super::types::{GroupCreateForm, GroupUpdateForm};
use crate::auth::AuthSource;
use crate::mock::MockTransport;
use crate::transport::HttpMethod;

const GROUP_ID: &str = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeef";
const USER_ID: &str = "11111111-2222-4333-8444-555555555555";
const PARENT_ID: &str = "cccccccc-dddd-4eee-8fff-aaaaaaaaaaaa";

fn group_json() -> serde_json::Value {
    json!({
        "id": GROUP_ID,
        "user_id": USER_ID,
        "parent_group_id": null,
        "name": "Engineering",
        "description": "Engineering team",
        "data": null,
        "meta": null,
        "permissions": null,
        "created_at": 1_717_000_000_i64,
        "updated_at": 1_717_000_001_i64,
        "member_count": 3
    })
}

// --- list ---

#[tokio::test]
async fn groups_list_sends_get_no_query_by_default() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/groups/",
        200,
        json!([group_json()]),
    );
    let r = GroupsResource::new(mock.clone(), AuthSource::Anonymous);
    let groups = r.list(None).await.unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].name, "Engineering");
    assert_eq!(groups[0].created_at, 1_717_000_000);
    assert_eq!(groups[0].member_count, Some(3));
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, "/api/v1/groups/");
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

#[tokio::test]
async fn groups_list_appends_share_query_param() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        "/api/v1/groups/?share=false",
        200,
        json!([]),
    );
    let r = GroupsResource::new(mock.clone(), AuthSource::Anonymous);
    let groups = r.list(Some(false)).await.unwrap();
    assert_eq!(groups.len(), 0);
    let calls = mock.calls();
    assert_eq!(
        calls[0].query,
        vec![("share".to_string(), "false".to_string())]
    );
}

// --- create ---

#[tokio::test]
async fn groups_create_posts_to_create_path_with_body() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(HttpMethod::Post, "/api/v1/groups/create", 200, group_json());
    let r = GroupsResource::new(mock.clone(), AuthSource::Anonymous);
    let form = GroupCreateForm {
        name: "Engineering".into(),
        description: "Engineering team".into(),
        parent_group_id: None,
        permissions: None,
        data: None,
    };
    let group = r.create(&form).await.unwrap();
    assert_eq!(group.id, GROUP_ID);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, "/api/v1/groups/create");
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["name"], "Engineering");
    assert_eq!(body["description"], "Engineering team");
    // optional fields absent when None
    assert!(body.get("parent_group_id").is_none());
}

#[tokio::test]
async fn groups_create_includes_parent_group_id_when_set() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(HttpMethod::Post, "/api/v1/groups/create", 200, group_json());
    let r = GroupsResource::new(mock.clone(), AuthSource::Anonymous);
    let form = GroupCreateForm {
        name: "Sub".into(),
        description: "Sub team".into(),
        parent_group_id: Some(PARENT_ID.into()),
        permissions: None,
        data: None,
    };
    r.create(&form).await.unwrap();
    let body = mock.calls()[0].body.clone().unwrap();
    assert_eq!(body["parent_group_id"], PARENT_ID);
}

// --- get ---

#[tokio::test]
async fn groups_get_sends_get_to_id_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/groups/id/{GROUP_ID}"),
        200,
        group_json(),
    );
    let r = GroupsResource::new(mock.clone(), AuthSource::Anonymous);
    let group = r.get(GROUP_ID).await.unwrap();
    assert_eq!(group.id, GROUP_ID);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, format!("/api/v1/groups/id/{GROUP_ID}"));
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

#[tokio::test]
async fn groups_get_rejects_non_uuid() {
    let mock = Arc::new(MockTransport::new());
    let r = GroupsResource::new(mock, AuthSource::Anonymous);
    let err = r.get("not-a-uuid").await.unwrap_err();
    assert!(matches!(
        err,
        crate::error::DokkClientError::InvalidInput(_)
    ));
}

// --- get_info ---

#[tokio::test]
async fn groups_get_info_sends_get_to_info_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/groups/id/{GROUP_ID}/info"),
        200,
        json!({
            "id": GROUP_ID,
            "user_id": USER_ID,
            "parent_group_id": null,
            "name": "Engineering",
            "description": "Engineering team",
            "member_count": 2,
            "created_at": 1_717_000_000_i64,
            "updated_at": 1_717_000_001_i64
        }),
    );
    let r = GroupsResource::new(mock.clone(), AuthSource::Anonymous);
    let info = r.get_info(GROUP_ID).await.unwrap();
    assert_eq!(info.name, "Engineering");
    assert_eq!(info.member_count, Some(2));
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, format!("/api/v1/groups/id/{GROUP_ID}/info"));
}

// --- export ---

#[tokio::test]
async fn groups_export_sends_get_to_export_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        &format!("/api/v1/groups/id/{GROUP_ID}/export"),
        200,
        {
            let mut v = group_json();
            v["user_ids"] = json!([USER_ID]);
            v
        },
    );
    let r = GroupsResource::new(mock.clone(), AuthSource::Anonymous);
    let export = r.export(GROUP_ID).await.unwrap();
    assert_eq!(export.group.id, GROUP_ID);
    assert_eq!(export.user_ids, vec![USER_ID]);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/groups/id/{GROUP_ID}/export")
    );
}

// --- update ---

#[tokio::test]
async fn groups_update_posts_to_update_path_with_body() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/groups/id/{GROUP_ID}/update"),
        200,
        group_json(),
    );
    let r = GroupsResource::new(mock.clone(), AuthSource::Anonymous);
    let form = GroupUpdateForm {
        name: "Engineering v2".into(),
        description: "Updated".into(),
        parent_group_id: None, // absent → keep existing
        permissions: None,
        data: None,
    };
    r.update(GROUP_ID, &form).await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/groups/id/{GROUP_ID}/update")
    );
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["name"], "Engineering v2");
    // absent outer → field not serialized
    assert!(body.get("parent_group_id").is_none());
}

#[tokio::test]
async fn groups_update_serializes_parent_group_id_tristate() {
    let mock = Arc::new(MockTransport::new());
    // Null → set to root
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/groups/id/{GROUP_ID}/update"),
        200,
        group_json(),
    );
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/groups/id/{GROUP_ID}/update"),
        200,
        group_json(),
    );
    let r = GroupsResource::new(mock.clone(), AuthSource::Anonymous);
    let null_form = GroupUpdateForm {
        name: "X".into(),
        description: String::new(),
        parent_group_id: Some(None), // null → set to root
        permissions: None,
        data: None,
    };
    r.update(GROUP_ID, &null_form).await.unwrap();
    let body0 = mock.calls()[0].body.clone().unwrap();
    assert_eq!(body0["parent_group_id"], serde_json::Value::Null);

    let id_form = GroupUpdateForm {
        name: "X".into(),
        description: String::new(),
        parent_group_id: Some(Some(PARENT_ID.into())), // id → reparent
        permissions: None,
        data: None,
    };
    r.update(GROUP_ID, &id_form).await.unwrap();
    let body1 = mock.calls()[1].body.clone().unwrap();
    assert_eq!(body1["parent_group_id"], PARENT_ID);
}

// --- add_users ---

#[tokio::test]
async fn groups_add_users_posts_user_ids() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/groups/id/{GROUP_ID}/users/add"),
        200,
        group_json(),
    );
    let r = GroupsResource::new(mock.clone(), AuthSource::Anonymous);
    r.add_users(GROUP_ID, &[USER_ID]).await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/groups/id/{GROUP_ID}/users/add")
    );
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["user_ids"][0], USER_ID);
}

// --- remove_users ---

#[tokio::test]
async fn groups_remove_users_posts_user_ids() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Post,
        &format!("/api/v1/groups/id/{GROUP_ID}/users/remove"),
        200,
        group_json(),
    );
    let r = GroupsResource::new(mock.clone(), AuthSource::Anonymous);
    r.remove_users(GROUP_ID, &[USER_ID]).await.unwrap();
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/groups/id/{GROUP_ID}/users/remove")
    );
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["user_ids"][0], USER_ID);
}

// --- delete ---

#[tokio::test]
async fn groups_delete_sends_delete_to_delete_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned_raw(
        HttpMethod::Delete,
        &format!("/api/v1/groups/id/{GROUP_ID}/delete"),
        200,
        "true",
    );
    let r = GroupsResource::new(mock.clone(), AuthSource::Anonymous);
    let result = r.delete(GROUP_ID).await.unwrap();
    assert!(result);
    let calls = mock.calls();
    assert_eq!(calls[0].method, HttpMethod::Delete);
    assert_eq!(
        calls[0].path,
        format!("/api/v1/groups/id/{GROUP_ID}/delete")
    );
    assert_eq!(calls[0].body_kind, crate::mock::BodyKind::Empty);
}
