//! MCP-service flow tests (mock store; no network).
#![allow(missing_docs, clippy::assert_is_empty)]

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use uuid::Uuid;

    use crate::error::ServerError;
    use crate::infra::MockMcpServerStore;

    use super::super::service::McpServerService;
    use super::super::types::{CreateMcpServerRequest, McpServerState, UpdateMcpServerRequest};

    fn service() -> McpServerService {
        let store = Arc::new(MockMcpServerStore::default());
        McpServerService::new(store, super::super::runtime::global().clone())
    }

    fn stdio_req(name: &str) -> CreateMcpServerRequest {
        CreateMcpServerRequest {
            name: name.to_string(),
            transport: "stdio".into(),
            enabled: true,
            url: None,
            command: Some("mcp-server-fs".into()),
            args: None,
            env: None,
            cwd: None,
            config: None,
        }
    }

    fn http_req(name: &str) -> CreateMcpServerRequest {
        CreateMcpServerRequest {
            name: name.to_string(),
            transport: "streamable-http".into(),
            enabled: true,
            url: Some("https://mcp.example.test/sse".into()),
            command: None,
            args: None,
            env: None,
            cwd: None,
            config: None,
        }
    }

    #[tokio::test]
    async fn create_list_get_happy_path() {
        let svc = service();
        let user = Uuid::now_v7();

        let created = svc.create(user, stdio_req("filesystem")).await.unwrap();
        assert_eq!(created.name, "filesystem");
        assert_eq!(created.transport, "stdio");
        assert!(created.enabled);
        assert_eq!(created.status.state, McpServerState::Connecting);

        let listed = svc.list(user).await.unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, created.id);

        let found = svc.get(created.id, user).await.unwrap();
        assert_eq!(found.id, created.id);
        assert_eq!(found.command.as_deref(), Some("mcp-server-fs"));
    }

    #[tokio::test]
    async fn streamable_http_create_happy_path() {
        let svc = service();
        let user = Uuid::now_v7();
        let created = svc.create(user, http_req("remote")).await.unwrap();
        assert_eq!(created.transport, "streamable-http");
        assert_eq!(created.url.as_deref(), Some("https://mcp.example.test/sse"));
        assert_eq!(created.command, None);
    }

    #[tokio::test]
    async fn stdio_requires_command() {
        let svc = service();
        let user = Uuid::now_v7();
        let mut req = stdio_req("filesystem");
        req.command = None;
        assert!(matches!(
            svc.create(user, req).await.unwrap_err(),
            ServerError::InvalidRequest(_)
        ));
    }

    #[tokio::test]
    async fn streamable_http_requires_url_and_rejects_stdio_fields() {
        let svc = service();
        let user = Uuid::now_v7();

        let mut no_url = http_req("remote");
        no_url.url = None;
        assert!(matches!(
            svc.create(user, no_url).await.unwrap_err(),
            ServerError::InvalidRequest(_)
        ));

        let mut cross = http_req("remote");
        cross.command = Some("ls".into());
        assert!(matches!(
            svc.create(user, cross).await.unwrap_err(),
            ServerError::InvalidRequest(_)
        ));
    }

    #[tokio::test]
    async fn stdio_rejects_url() {
        let svc = service();
        let user = Uuid::now_v7();
        let mut req = stdio_req("filesystem");
        req.url = Some("https://x.test".into());
        assert!(matches!(
            svc.create(user, req).await.unwrap_err(),
            ServerError::InvalidRequest(_)
        ));
    }

    #[tokio::test]
    async fn blank_name_and_unknown_transport_are_invalid() {
        let svc = service();
        let user = Uuid::now_v7();
        assert!(matches!(
            svc.create(user, stdio_req("   ")).await.unwrap_err(),
            ServerError::InvalidRequest(_)
        ));

        let mut unknown = stdio_req("x");
        unknown.transport = "sse".into();
        assert!(matches!(
            svc.create(user, unknown).await.unwrap_err(),
            ServerError::InvalidRequest(_)
        ));
    }

    #[tokio::test]
    async fn duplicate_name_is_conflict() {
        let svc = service();
        let user = Uuid::now_v7();
        svc.create(user, stdio_req("filesystem")).await.unwrap();
        let err = svc.create(user, stdio_req("filesystem")).await.unwrap_err();
        assert!(matches!(err, ServerError::Conflict(_)));
    }

    #[tokio::test]
    async fn update_merges_and_renames() {
        let svc = service();
        let user = Uuid::now_v7();
        let created = svc.create(user, stdio_req("filesystem")).await.unwrap();

        let updated = svc
            .update(
                created.id,
                user,
                UpdateMcpServerRequest {
                    name: Some("renamed".into()),
                    enabled: Some(false),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(updated.name, "renamed");
        assert!(!updated.enabled);
        assert_eq!(updated.transport, "stdio");
        assert_eq!(updated.command.as_deref(), Some("mcp-server-fs"));
    }

    #[tokio::test]
    async fn update_to_invalid_merged_transport_is_invalid() {
        let svc = service();
        let user = Uuid::now_v7();
        let created = svc.create(user, stdio_req("filesystem")).await.unwrap();

        let err = svc
            .update(
                created.id,
                user,
                UpdateMcpServerRequest {
                    transport: Some("streamable-http".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap_err();
        assert!(matches!(err, ServerError::InvalidRequest(_)));
    }

    #[tokio::test]
    async fn ownership_negative_get_update_delete_connect() {
        let svc = service();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let created = svc.create(owner, stdio_req("filesystem")).await.unwrap();

        assert!(matches!(
            svc.get(created.id, other).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert!(matches!(
            svc.update(created.id, other, UpdateMcpServerRequest::default())
                .await
                .unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert!(matches!(
            svc.delete(created.id, other).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert!(matches!(
            svc.connect(created.id, other).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert!(matches!(
            svc.disconnect(created.id, other).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert!(matches!(
            svc.status(created.id, other).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert!(matches!(
            svc.tools(created.id, other).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert!(svc.list(other).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn connect_disconnect_restart_status_tools_and_delete() {
        let svc = service();
        let user = Uuid::now_v7();
        let created = svc.create(user, stdio_req("filesystem")).await.unwrap();

        let connected = svc.connect(created.id, user).await.unwrap();
        assert!(connected.enabled);
        assert_eq!(connected.status.state, McpServerState::Connecting);
        let disconnected = svc.disconnect(created.id, user).await.unwrap();
        assert!(!disconnected.enabled);
        assert_eq!(disconnected.status.state, McpServerState::Disabled);

        let restarted = svc.restart(created.id, user).await.unwrap();
        assert_eq!(restarted.id, created.id);
        assert!(!restarted.enabled);
        assert_eq!(restarted.status.state, McpServerState::Disabled);

        let status = svc.status(created.id, user).await.unwrap();
        assert_eq!(status.state, McpServerState::Disabled);

        assert!(matches!(
            svc.tools(created.id, user).await.unwrap_err(),
            ServerError::Conflict(_)
        ));

        assert!(svc.delete(created.id, user).await.unwrap());
        assert!(matches!(
            svc.delete(created.id, user).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
    }

    #[tokio::test]
    async fn http_mcp_server_create_and_list_require_bearer_auth() {
        use axum::http::StatusCode;
        use serde_json::json;

        use crate::auth::flow_tests::{api_key, bearer_req, body_json, harness, send};

        let h = harness();
        let user = Uuid::now_v7();
        let key = api_key(&h, user).await;
        let created = send(
            &h.app,
            bearer_req(
                "POST",
                "/api/v1/mcp/servers",
                &key,
                Some(json!({
                    "name":"files",
                    "transport":"stdio",
                    "command":"mcp-server-fs"
                })),
            ),
        )
        .await;
        assert_eq!(created.status(), StatusCode::OK);
        let created_body = body_json(created).await;
        assert_eq!(created_body["name"], "files");
        assert_eq!(created_body["status"]["state"], "connecting");

        let listed = send(&h.app, bearer_req("GET", "/api/v1/mcp/servers", &key, None)).await;
        assert_eq!(listed.status(), StatusCode::OK);
        assert_eq!(body_json(listed).await.as_array().unwrap().len(), 1);
    }
}
