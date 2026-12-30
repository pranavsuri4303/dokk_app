//! Workspace-service flow tests (mock store; no network).
#![allow(missing_docs, clippy::assert_is_empty)]

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use uuid::Uuid;

    use crate::error::ServerError;
    use crate::infra::{MockChatStore, MockWorkspaceStore};

    use super::super::service::WorkspaceService;
    use super::super::types::{
        CreateWorkspaceRequest, EnvironmentResource, RenameWorkspaceRequest,
        ReplaceWorkspaceResourcesRequest,
    };

    fn service() -> WorkspaceService {
        WorkspaceService::new(
            Arc::new(MockWorkspaceStore::default()),
            Arc::new(MockChatStore::default()),
        )
    }

    fn dir(path: &str) -> EnvironmentResource {
        EnvironmentResource {
            kind: "dir".into(),
            path: path.into(),
        }
    }

    fn paths(resources: &[EnvironmentResource]) -> Vec<&str> {
        resources.iter().map(|r| r.path.as_str()).collect()
    }

    #[tokio::test]
    async fn create_or_resolve_list_get_happy_path() {
        let svc = service();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();

        let alpha = svc.create(owner, "/work/alpha").await.unwrap();
        assert!(alpha.created);
        let workspace = &alpha.workspace;
        assert_eq!(workspace.title, "alpha");
        assert_eq!(workspace.path, "/work/alpha");
        assert_eq!(workspace.default_environment_id, workspace.id);
        assert_eq!(workspace.environment.id, workspace.id);
        assert_eq!(workspace.environment.resources, vec![dir("/work/alpha")]);
        assert!(workspace.session_ids.is_empty());
        assert_eq!(workspace.updated_at, workspace.created_at);
        assert_eq!(workspace.environment.created_at, workspace.created_at);
        assert_eq!(workspace.environment.updated_at, workspace.updated_at);

        let beta = svc.create(owner, "/work/beta").await.unwrap();
        assert!(beta.created);
        let listed = svc.list(owner).await.unwrap();
        assert_eq!(
            listed.iter().map(|w| w.id).collect::<Vec<_>>(),
            vec![beta.workspace.id, workspace.id]
        );

        // Creating over a directory already used as main resolves instead of duplicating.
        let resolved = svc.create(owner, "/work/alpha").await.unwrap();
        assert!(!resolved.created);
        assert_eq!(resolved.workspace.id, workspace.id);
        assert_eq!(resolved.workspace.title, "alpha");
        let with_slash = svc.create(owner, "/work/alpha/").await.unwrap();
        assert!(!with_slash.created);
        assert_eq!(with_slash.workspace.id, workspace.id);
        assert_eq!(svc.list(owner).await.unwrap().len(), 2);

        let fetched = svc.get(workspace.id, owner).await.unwrap();
        assert_eq!(&fetched, workspace);
        assert!(matches!(
            svc.get(Uuid::now_v7(), owner).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert!(matches!(
            svc.get(workspace.id, other).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert!(svc.list(other).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn create_or_resolve_picks_first_workspace_in_registry_order_and_keeps_title() {
        let svc = service();
        let owner = Uuid::now_v7();

        let alpha = svc.create(owner, "/work/shared").await.unwrap().workspace;
        let alpha = svc.rename(alpha.id, owner, "Alpha Title").await.unwrap();

        let beta = svc.create(owner, "/work/other").await.unwrap().workspace;
        let env = svc
            .set_resources(beta.id, owner, &[dir("/work/shared"), dir("/work/extra")])
            .await
            .unwrap();
        assert_eq!(paths(&env.resources), vec!["/work/shared", "/work/extra"]);

        // Beta is newer, so it leads registry order and is the first match.
        let resolved = svc.create(owner, "/work/shared").await.unwrap();
        assert!(!resolved.created);
        assert_eq!(resolved.workspace.id, beta.id);
        assert_eq!(resolved.workspace.title, "other");
        assert_eq!(svc.list(owner).await.unwrap().len(), 2);
        assert_eq!(svc.get(alpha.id, owner).await.unwrap().title, "Alpha Title");
    }

    #[tokio::test]
    async fn rename_trims_validates_is_noop_for_same_title_and_allows_duplicates() {
        let svc = service();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let created = svc
            .create(owner, "/work/rename-me")
            .await
            .unwrap()
            .workspace;

        let renamed = svc.rename(created.id, owner, "  Renamed  ").await.unwrap();
        assert_eq!(renamed.title, "Renamed");
        assert_eq!(renamed.id, created.id);
        assert_eq!(renamed.created_at, created.created_at);
        assert!(renamed.updated_at >= created.updated_at);
        assert_eq!(renamed.environment.id, created.environment.id);
        assert_eq!(renamed.environment.resources, created.environment.resources);
        assert_eq!(
            renamed.environment.created_at,
            created.environment.created_at
        );

        // Same trimmed title writes nothing: updated_at does not move.
        let again = svc.rename(created.id, owner, "Renamed").await.unwrap();
        assert_eq!(again, renamed);
        assert_eq!(again.updated_at, renamed.updated_at);

        for blank in ["", "   ", "\t\n"] {
            let err = svc.rename(created.id, owner, blank).await.unwrap_err();
            assert!(matches!(err, ServerError::InvalidRequest(_)));
        }
        assert_eq!(svc.get(created.id, owner).await.unwrap().title, "Renamed");

        // Duplicate titles across workspaces are allowed.
        let second = svc.create(owner, "/work/second").await.unwrap().workspace;
        let duplicate = svc.rename(second.id, owner, "Renamed").await.unwrap();
        assert_eq!(duplicate.title, "Renamed");

        assert!(matches!(
            svc.rename(created.id, other, "hijack").await.unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert_eq!(svc.get(created.id, owner).await.unwrap().title, "Renamed");
        assert!(matches!(
            svc.rename(Uuid::now_v7(), owner, "gone").await.unwrap_err(),
            ServerError::NotFound(_)
        ));
    }

    #[tokio::test]
    async fn set_resources_replaces_ordered_list_main_first_and_never_writes_on_error() {
        let svc = service();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let created = svc.create(owner, "/work/a").await.unwrap().workspace;
        let second = svc.create(owner, "/work/b").await.unwrap().workspace;

        let env = svc
            .set_resources(created.id, owner, &[dir("/work/b/"), dir("/work/a/")])
            .await
            .unwrap();
        assert_eq!(env.id, created.id);
        assert_eq!(paths(&env.resources), vec!["/work/b", "/work/a"]);
        assert!(env.updated_at >= created.updated_at);
        let after = svc.get(created.id, owner).await.unwrap();
        assert_eq!(after.path, "/work/b");
        assert_eq!(after.environment, env);
        assert_eq!(after.title, "a");
        assert_eq!(svc.get(second.id, owner).await.unwrap().path, "/work/b");

        let invalid: Vec<Vec<EnvironmentResource>> = vec![
            vec![],
            vec![dir("/work/a"), dir("/work/a/")],
            vec![
                dir("/work/a"),
                EnvironmentResource {
                    kind: "file".into(),
                    path: "/work/a".into(),
                },
            ],
            vec![dir("relative/dir")],
            vec![dir("   ")],
        ];
        for bad in invalid {
            let err = svc
                .set_resources(created.id, owner, &bad)
                .await
                .unwrap_err();
            assert!(
                matches!(err, ServerError::InvalidRequest(_)),
                "expected invalid request for {bad:?}"
            );
        }
        let unchanged = svc.get(created.id, owner).await.unwrap();
        assert_eq!(unchanged.environment, env);
        assert_eq!(unchanged.updated_at, after.updated_at);

        assert!(matches!(
            svc.set_resources(created.id, other, &[dir("/work/b")])
                .await
                .unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert_eq!(svc.get(created.id, owner).await.unwrap().environment, env);
        assert!(matches!(
            svc.set_resources(Uuid::now_v7(), owner, &[dir("/work/a")])
                .await
                .unwrap_err(),
            ServerError::NotFound(_)
        ));
    }

    #[tokio::test]
    async fn delete_removes_registration_and_is_owner_scoped() {
        let svc = service();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let created = svc.create(owner, "/work/doomed").await.unwrap().workspace;

        assert!(matches!(
            svc.delete(created.id, other).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert_eq!(svc.get(created.id, owner).await.unwrap().id, created.id);

        assert!(svc.delete(created.id, owner).await.unwrap());
        assert!(matches!(
            svc.get(created.id, owner).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert!(matches!(
            svc.delete(created.id, owner).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert!(svc.list(owner).await.unwrap().is_empty());
        assert!(matches!(
            svc.delete(Uuid::now_v7(), owner).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
    }

    #[tokio::test]
    async fn list_sessions_is_empty_for_owned_workspace_and_not_found_otherwise() {
        let svc = service();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let created = svc.create(owner, "/work/sessions").await.unwrap().workspace;

        assert!(svc
            .list_sessions(created.id, owner)
            .await
            .unwrap()
            .is_empty());
        assert!(matches!(
            svc.list_sessions(created.id, other).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
        assert!(matches!(
            svc.list_sessions(Uuid::now_v7(), owner).await.unwrap_err(),
            ServerError::NotFound(_)
        ));
    }

    #[tokio::test]
    async fn create_rejects_blank_or_relative_paths_and_normalizes_spelling() {
        let svc = service();
        let owner = Uuid::now_v7();

        for bad in ["", "   ", "relative/path", "./x", "../x"] {
            let err = svc.create(owner, bad).await.unwrap_err();
            assert!(
                matches!(err, ServerError::InvalidRequest(_)),
                "expected invalid request for {bad:?}"
            );
        }
        assert!(svc.list(owner).await.unwrap().is_empty());

        let root = svc.create(owner, "/").await.unwrap();
        assert!(root.created);
        assert_eq!(root.workspace.title, "/");
        assert_eq!(root.workspace.path, "/");

        let nested = svc.create(owner, "/work//nested/").await.unwrap();
        assert_eq!(nested.workspace.path, "/work/nested");
        assert_eq!(nested.workspace.title, "nested");
        let resolved = svc.create(owner, "/work/nested").await.unwrap();
        assert!(!resolved.created);
        assert_eq!(resolved.workspace.id, nested.workspace.id);
    }

    #[tokio::test]
    async fn wire_shape_matches_the_workspaces_slice() {
        let svc = service();
        let owner = Uuid::now_v7();
        let response = svc.create(owner, "/work/wire").await.unwrap();
        let value = serde_json::to_value(&response).unwrap();
        assert_eq!(value["created"], true);

        let workspace = &value["workspace"];
        let mut keys: Vec<&str> = workspace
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
                "defaultEnvironmentId",
                "environment",
                "id",
                "path",
                "sessionIds",
                "title",
                "updatedAt"
            ]
        );
        assert_eq!(
            workspace["defaultEnvironmentId"],
            serde_json::json!(workspace["id"])
        );
        assert_eq!(workspace["path"], "/work/wire");
        assert_eq!(workspace["sessionIds"], serde_json::json!([]));
        assert!(workspace["createdAt"]
            .as_str()
            .is_some_and(|s| s.contains('T')));

        let environment = &workspace["environment"];
        let mut env_keys: Vec<&str> = environment
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        env_keys.sort_unstable();
        assert_eq!(env_keys, vec!["createdAt", "id", "resources", "updatedAt"]);
        assert_eq!(environment["id"], workspace["id"]);
        assert_eq!(
            environment["resources"],
            serde_json::json!([{ "kind": "dir", "path": "/work/wire" }])
        );
        assert!(environment["updatedAt"]
            .as_str()
            .is_some_and(|s| s.contains('T')));

        let create: CreateWorkspaceRequest =
            serde_json::from_value(serde_json::json!({ "path": "/work/wire" })).unwrap();
        assert_eq!(create.path, "/work/wire");
        assert!(serde_json::from_value::<CreateWorkspaceRequest>(serde_json::json!({})).is_err());

        let rename: RenameWorkspaceRequest =
            serde_json::from_value(serde_json::json!({ "title": "T" })).unwrap();
        assert_eq!(rename.title, "T");
        assert!(serde_json::from_value::<RenameWorkspaceRequest>(serde_json::json!({})).is_err());

        let replace: ReplaceWorkspaceResourcesRequest = serde_json::from_value(serde_json::json!({
            "resources": [{ "kind": "dir", "path": "/work/wire" }]
        }))
        .unwrap();
        assert_eq!(replace.resources, vec![dir("/work/wire")]);
        assert!(serde_json::from_value::<ReplaceWorkspaceResourcesRequest>(
            serde_json::json!({ "resources": [{ "kind": "dir" }] })
        )
        .is_err());
        assert!(serde_json::from_value::<ReplaceWorkspaceResourcesRequest>(
            serde_json::json!({ "resources": [{ "path": "/work/wire" }] })
        )
        .is_err());
        assert!(
            serde_json::from_value::<ReplaceWorkspaceResourcesRequest>(serde_json::json!({}))
                .is_err()
        );

        let renamed = svc
            .rename(response.workspace.id, owner, "Renamed")
            .await
            .unwrap();
        assert_eq!(serde_json::to_value(&renamed).unwrap()["title"], "Renamed");
        assert!(svc
            .list_sessions(response.workspace.id, owner)
            .await
            .unwrap()
            .is_empty());

        let env = svc
            .set_resources(response.workspace.id, owner, &[dir("/work/wire")])
            .await
            .unwrap();
        let env_value = serde_json::to_value(&env).unwrap();
        assert_eq!(
            env_value["resources"],
            serde_json::json!([{ "kind": "dir", "path": "/work/wire" }])
        );
        assert!(env_value.get("createdAt").is_some());
        assert!(env_value.get("created_at").is_none());
    }

    #[tokio::test]
    async fn http_workspace_create_and_list_require_bearer_auth() {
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
                "/api/v1/workspaces",
                &key,
                Some(json!({"path":"/workspace/flow"})),
            ),
        )
        .await;
        assert_eq!(created.status(), StatusCode::OK);
        let body = body_json(created).await;
        assert_eq!(body["workspace"]["path"], "/workspace/flow");

        let listed = send(&h.app, bearer_req("GET", "/api/v1/workspaces", &key, None)).await;
        assert_eq!(listed.status(), StatusCode::OK);
        assert_eq!(body_json(listed).await.as_array().unwrap().len(), 1);
    }
}
