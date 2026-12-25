//! Wire-shape tests for the `tools` domain (R4).

use std::sync::Arc;

use serde_json::json;

use crate::auth::AuthSource;
use crate::mock::MockTransport;
use crate::transport::HttpMethod;

use super::core::ToolsResource;
use super::types::{ToolCreateForm, ToolUpdateForm};

// Synthetic UUIDs — no real data (R9).
const SERVER_ID: &str = "11111111-2222-4333-8444-555555555555";
const USER_ID: &str = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
const SERVERS_PATH: &str = "/api/v1/tools/servers";

fn sample_server_json() -> serde_json::Value {
    json!({
        "id": SERVER_ID,
        "user_id": USER_ID,
        "name": "Test MCP Server",
        "url": "http://mcp.example.test/sse",
        "config": null,
        "created_at": "2026-01-01T00:00:00Z",
        "updated_at": "2026-01-01T00:00:00Z"
    })
}

// --- list_servers ---

#[tokio::test]
async fn list_servers_uses_get_on_servers_path() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(
        HttpMethod::Get,
        SERVERS_PATH,
        200,
        json!([sample_server_json()]),
    );

    let resource = ToolsResource::new(mock.clone(), AuthSource::Anonymous);
    let servers = resource.list_servers().await.unwrap();

    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0].id, SERVER_ID);
    assert_eq!(servers[0].name, "Test MCP Server");
    assert_eq!(servers[0].url, "http://mcp.example.test/sse");
    assert_eq!(servers[0].config, None);
    assert_eq!(servers[0].created_at, "2026-01-01T00:00:00Z");

    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, SERVERS_PATH);
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

#[tokio::test]
async fn list_servers_decodes_config_blob() {
    let mock = Arc::new(MockTransport::new());
    let mut srv = sample_server_json();
    srv["config"] = json!({"type": "stdio", "path": "/usr/bin/mcp"});
    mock.canned(HttpMethod::Get, SERVERS_PATH, 200, json!([srv]));

    let resource = ToolsResource::new(mock.clone(), AuthSource::Anonymous);
    let servers = resource.list_servers().await.unwrap();

    let cfg = servers[0].config.as_ref().unwrap();
    assert_eq!(cfg["type"], "stdio");
}

// --- create_server ---

#[tokio::test]
async fn create_server_posts_name_and_url_no_config() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(HttpMethod::Post, SERVERS_PATH, 200, sample_server_json());

    let resource = ToolsResource::new(mock.clone(), AuthSource::Anonymous);
    let form = ToolCreateForm {
        name: "My Server".into(),
        url: "http://mcp.example.test/sse".into(),
        config: None,
    };
    let server = resource.create_server(&form).await.unwrap();
    assert_eq!(server.id, SERVER_ID);

    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, SERVERS_PATH);
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["name"], "My Server");
    assert_eq!(body["url"], "http://mcp.example.test/sse");
    // config absent (skip_serializing_if = None) — not invented
    assert!(!body.as_object().unwrap().contains_key("config"));
}

#[tokio::test]
async fn create_server_includes_config_when_set() {
    let mock = Arc::new(MockTransport::new());
    mock.canned(HttpMethod::Post, SERVERS_PATH, 200, sample_server_json());

    let resource = ToolsResource::new(mock.clone(), AuthSource::Anonymous);
    let form = ToolCreateForm {
        name: "My Server".into(),
        url: "http://mcp.example.test/sse".into(),
        config: Some(json!({"auth_type": "none"})),
    };
    resource.create_server(&form).await.unwrap();

    let calls = mock.calls();
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["config"]["auth_type"], "none");
}

// --- get_server ---

#[tokio::test]
async fn get_server_uses_get_with_id_in_path() {
    let expected_path = format!("{SERVERS_PATH}/{SERVER_ID}");
    let mock = Arc::new(MockTransport::new());
    mock.canned(HttpMethod::Get, &expected_path, 200, sample_server_json());

    let resource = ToolsResource::new(mock.clone(), AuthSource::Anonymous);
    let server = resource.get_server(SERVER_ID).await.unwrap();
    assert_eq!(server.id, SERVER_ID);

    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].path, expected_path);
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}

#[tokio::test]
async fn get_server_percent_encodes_id() {
    // UUIDs are alphanumeric + hyphens — verify encode_path_segment is applied
    // by using an id with a space character.
    let weird_id = "id with space";
    let encoded_path = "/api/v1/tools/servers/id%20with%20space";
    let mock = Arc::new(MockTransport::new());
    mock.canned(HttpMethod::Get, encoded_path, 200, sample_server_json());

    let resource = ToolsResource::new(mock.clone(), AuthSource::Anonymous);
    resource.get_server(weird_id).await.unwrap();

    let calls = mock.calls();
    assert_eq!(calls[0].path, encoded_path);
}

// --- update_server ---

#[tokio::test]
async fn update_server_posts_to_id_update_path() {
    let expected_path = format!("{SERVERS_PATH}/{SERVER_ID}/update");
    let mock = Arc::new(MockTransport::new());
    mock.canned(HttpMethod::Post, &expected_path, 200, sample_server_json());

    let resource = ToolsResource::new(mock.clone(), AuthSource::Anonymous);
    let update_form = ToolUpdateForm {
        name: Some("Renamed".into()),
        ..Default::default()
    };
    let server = resource
        .update_server(SERVER_ID, &update_form)
        .await
        .unwrap();
    assert_eq!(server.id, SERVER_ID);

    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].path, expected_path);
    let body = calls[0].body.as_ref().unwrap();
    assert_eq!(body["name"], "Renamed");
    // url absent — skip_serializing_if
    assert!(!body.as_object().unwrap().contains_key("url"));
}

#[tokio::test]
async fn update_server_omits_absent_fields() {
    let expected_path = format!("{SERVERS_PATH}/{SERVER_ID}/update");
    let mock = Arc::new(MockTransport::new());
    mock.canned(HttpMethod::Post, &expected_path, 200, sample_server_json());

    let resource = ToolsResource::new(mock.clone(), AuthSource::Anonymous);
    resource
        .update_server(SERVER_ID, &ToolUpdateForm::default())
        .await
        .unwrap();

    let calls = mock.calls();
    let body = calls[0].body.as_ref().unwrap();
    let obj = body.as_object().unwrap();
    assert!(!obj.contains_key("name"));
    assert!(!obj.contains_key("url"));
    assert!(!obj.contains_key("config"));
}

#[tokio::test]
async fn update_server_sends_url_field() {
    let expected_path = format!("{SERVERS_PATH}/{SERVER_ID}/update");
    let mock = Arc::new(MockTransport::new());
    mock.canned(HttpMethod::Post, &expected_path, 200, sample_server_json());

    let resource = ToolsResource::new(mock.clone(), AuthSource::Anonymous);
    let update_form = ToolUpdateForm {
        url: Some("http://new.example.test/mcp".into()),
        ..Default::default()
    };
    resource
        .update_server(SERVER_ID, &update_form)
        .await
        .unwrap();

    let body = mock.calls()[0].body.as_ref().unwrap().clone();
    assert_eq!(body["url"], "http://new.example.test/mcp");
    assert!(!body.as_object().unwrap().contains_key("name"));
}

// --- delete_server ---

#[tokio::test]
async fn delete_server_sends_delete_with_id_in_path() {
    let expected_path = format!("{SERVERS_PATH}/{SERVER_ID}");
    let mock = Arc::new(MockTransport::new());
    mock.canned_raw(HttpMethod::Delete, &expected_path, 200, "true");

    let resource = ToolsResource::new(mock.clone(), AuthSource::Anonymous);
    let result = resource.delete_server(SERVER_ID).await.unwrap();
    assert!(result);

    let calls = mock.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Delete);
    assert_eq!(calls[0].path, expected_path);
    assert_eq!(calls[0].body_kind, crate::mock::BodyKind::Empty);
}

#[tokio::test]
async fn delete_server_path_has_no_query_params() {
    let expected_path = format!("{SERVERS_PATH}/{SERVER_ID}");
    let mock = Arc::new(MockTransport::new());
    mock.canned_raw(HttpMethod::Delete, &expected_path, 200, "true");

    let resource = ToolsResource::new(mock.clone(), AuthSource::Anonymous);
    resource.delete_server(SERVER_ID).await.unwrap();

    let calls = mock.calls();
    assert_eq!(calls[0].query, Vec::<(String, String)>::new());
}
