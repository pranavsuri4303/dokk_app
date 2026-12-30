//! Workspace session-account service flow tests (mock stores; no network).
#![allow(missing_docs, clippy::assert_is_empty, clippy::too_many_lines)]

use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::error::ServerError;
use crate::infra::{MockChatStore, MockWorkspaceStore};
use crate::store::{ChatRecord, ChatStore};

use super::service::WorkspaceService;
use super::types::EnvironmentResource;

fn service() -> (WorkspaceService, Arc<MockChatStore>) {
    let chats = Arc::new(MockChatStore::default());
    let svc = WorkspaceService::new(Arc::new(MockWorkspaceStore::default()), chats.clone());
    (svc, chats)
}

fn chat(user_id: Uuid, created_at: DateTime<Utc>) -> ChatRecord {
    ChatRecord {
        id: Uuid::now_v7(),
        user_id,
        title: Some("session".into()),
        chat: json!({"history": {"messages": {}}}),
        current_message_id: None,
        folder_id: None,
        share_id: None,
        archived_at: None,
        meta: None,
        created_at,
        updated_at: created_at,
    }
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
async fn service_attach_list_detach_orders_sessions_and_ownership_negatives() {
    let (svc, chats) = service();
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    let base = Utc::now();

    let created = svc.create(owner, "/work/alpha").await.unwrap().workspace;
    let env = svc
        .set_resources(
            created.id,
            owner,
            &[
                dir("/work/alpha"),
                dir("/work/extra"),
                dir("/work/extra/nested"),
                dir("/work/alpha/inside"),
                dir("/work/other"),
            ],
        )
        .await
        .unwrap();
    assert_eq!(
        paths(&env.resources),
        vec![
            "/work/alpha",
            "/work/extra",
            "/work/extra/nested",
            "/work/alpha/inside",
            "/work/other"
        ]
    );

    let s1 = chat(owner, base);
    let s2 = chat(owner, base + Duration::seconds(1));
    let foreign = chat(other, base + Duration::seconds(2));
    chats.insert_chat(s1.clone()).await;
    chats.insert_chat(s2.clone()).await;
    chats.insert_chat(foreign.clone()).await;

    let attached = svc.attach_session(created.id, owner, s1.id).await.unwrap();
    assert_eq!(attached.session_id, s1.id);
    assert_eq!(attached.environment_id, Some(created.id));
    assert_eq!(attached.main_directory, "/work/alpha");
    assert_eq!(attached.directories, vec!["/work/extra", "/work/other"]);
    assert_eq!(attached.created_at, s1.created_at.timestamp_millis());

    let before = svc.get(created.id, owner).await.unwrap();
    assert_eq!(before.session_ids, vec![s1.id]);
    svc.attach_session(created.id, owner, s2.id).await.unwrap();

    // Newest attachment first, each entry carries the current environment read model.
    let sessions = svc.list_sessions(created.id, owner).await.unwrap();
    assert_eq!(
        sessions.iter().map(|s| s.session_id).collect::<Vec<_>>(),
        vec![s2.id, s1.id]
    );
    assert!(sessions.iter().all(|s| s.environment_id == Some(created.id)
        && s.main_directory == "/work/alpha"
        && s.directories == vec!["/work/extra", "/work/other"]));
    assert_eq!(sessions[1].created_at, s1.created_at.timestamp_millis());
    assert_eq!(sessions[0].created_at, s2.created_at.timestamp_millis());

    let after_attach = svc.get(created.id, owner).await.unwrap();
    assert_eq!(after_attach.session_ids, vec![s2.id, s1.id]);
    assert_eq!(after_attach.environment.id, before.environment.id);
    assert_eq!(
        after_attach.environment.resources,
        before.environment.resources
    );
    assert!(after_attach.updated_at >= before.updated_at);
    let listed = svc.list(owner).await.unwrap();
    assert_eq!(listed[0].session_ids, vec![s2.id, s1.id]);

    // Resolving over the main directory keeps the accounted sessions.
    let resolved = svc.create(owner, "/work/alpha/").await.unwrap();
    assert!(!resolved.created);
    assert_eq!(resolved.workspace.session_ids, vec![s2.id, s1.id]);

    // Re-attaching to the same workspace is a no-op that keeps order and updatedAt.
    let steady = svc.get(created.id, owner).await.unwrap();
    svc.attach_session(created.id, owner, s2.id).await.unwrap();
    let after_noop = svc.get(created.id, owner).await.unwrap();
    assert_eq!(after_noop.session_ids, vec![s2.id, s1.id]);
    assert_eq!(after_noop.updated_at, steady.updated_at);

    // A session another workspace accounts conflicts and nothing is written.
    let second = svc.create(owner, "/work/beta").await.unwrap().workspace;
    let err = svc
        .attach_session(second.id, owner, s1.id)
        .await
        .unwrap_err();
    assert!(matches!(err, ServerError::Conflict(_)));
    assert!(svc
        .list_sessions(second.id, owner)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        svc.get(created.id, owner).await.unwrap().session_ids,
        vec![s2.id, s1.id]
    );

    // Ownership negatives: foreign or missing session, foreign or missing workspace.
    assert!(matches!(
        svc.attach_session(created.id, owner, foreign.id)
            .await
            .unwrap_err(),
        ServerError::NotFound(_)
    ));
    assert!(matches!(
        svc.attach_session(created.id, owner, Uuid::now_v7())
            .await
            .unwrap_err(),
        ServerError::NotFound(_)
    ));
    assert!(matches!(
        svc.attach_session(created.id, other, s1.id)
            .await
            .unwrap_err(),
        ServerError::NotFound(_)
    ));
    assert!(matches!(
        svc.attach_session(Uuid::now_v7(), owner, s1.id)
            .await
            .unwrap_err(),
        ServerError::NotFound(_)
    ));
    assert!(matches!(
        svc.list_sessions(created.id, other).await.unwrap_err(),
        ServerError::NotFound(_)
    ));
    assert!(matches!(
        svc.detach_session(created.id, other, s1.id)
            .await
            .unwrap_err(),
        ServerError::NotFound(_)
    ));
    assert!(matches!(
        svc.detach_session(created.id, owner, foreign.id)
            .await
            .unwrap_err(),
        ServerError::NotFound(_)
    ));
    assert!(matches!(
        svc.detach_session(Uuid::now_v7(), owner, s1.id)
            .await
            .unwrap_err(),
        ServerError::NotFound(_)
    ));
    assert_eq!(
        svc.get(created.id, owner).await.unwrap().session_ids,
        vec![s2.id, s1.id],
        "failed calls must not write"
    );

    // Detach is scoped to the named workspace and idempotent; a detached session moves freely.
    assert!(!svc.detach_session(second.id, owner, s1.id).await.unwrap());
    assert!(svc.detach_session(created.id, owner, s1.id).await.unwrap());
    assert!(!svc.detach_session(created.id, owner, s1.id).await.unwrap());
    assert_eq!(
        svc.list_sessions(created.id, owner)
            .await
            .unwrap()
            .iter()
            .map(|s| s.session_id)
            .collect::<Vec<_>>(),
        vec![s2.id]
    );
    svc.attach_session(second.id, owner, s1.id).await.unwrap();
    assert_eq!(
        svc.list_sessions(second.id, owner)
            .await
            .unwrap()
            .iter()
            .map(|s| s.session_id)
            .collect::<Vec<_>>(),
        vec![s1.id]
    );

    // A session whose chat row is gone drops out of the account and the workspace view.
    chats.delete_chat(s2.id).await.unwrap();
    assert!(svc
        .list_sessions(created.id, owner)
        .await
        .unwrap()
        .is_empty());
    assert!(svc
        .get(created.id, owner)
        .await
        .unwrap()
        .session_ids
        .is_empty());

    // Deleting the workspace removes its account; the session remains usable elsewhere.
    assert!(svc.delete(second.id, owner).await.unwrap());
    let third = svc.create(owner, "/work/gamma").await.unwrap().workspace;
    svc.attach_session(third.id, owner, s1.id).await.unwrap();
    assert_eq!(
        svc.get(third.id, owner).await.unwrap().session_ids,
        vec![s1.id]
    );
}
