//! Workspace-scoped session search tests (mock stores; no network).
#![allow(missing_docs, clippy::assert_is_empty)]

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::Utc;
    use uuid::Uuid;

    use crate::error::ServerError;
    use crate::infra::search_mocks::{MockSearchMessage, MockSessionSearchStore};
    use crate::infra::MockWorkspaceStore;
    use crate::knowledge::embedder::DeterministicEmbedder;
    use crate::store::{WorkspaceRecord, WorkspaceResourceRecord, WorkspaceStore};

    use super::super::service::SearchService;
    use super::super::types::{SearchQuery, SearchScope};

    fn message(
        session_id: Uuid,
        role: &str,
        content: &str,
        created_at: chrono::DateTime<Utc>,
    ) -> MockSearchMessage {
        MockSearchMessage::new(session_id, None, role, content, created_at)
    }

    fn query(q: &str) -> SearchQuery {
        SearchQuery {
            q: q.to_string(),
            scope: None,
            fields: None,
            limit: None,
        }
    }

    fn service_with(messages: Vec<MockSearchMessage>) -> SearchService {
        SearchService::with_embedder(
            Arc::new(MockSessionSearchStore::with_messages(messages)),
            Arc::new(DeterministicEmbedder),
        )
    }

    async fn workspace_with_sessions(
        store: &MockWorkspaceStore,
        owner: Uuid,
        sessions: &[Uuid],
    ) -> Uuid {
        let id = Uuid::now_v7();
        let now = Utc::now();
        store
            .create(
                WorkspaceRecord {
                    id,
                    user_id: owner,
                    title: "ws".into(),
                    created_at: now,
                    updated_at: now,
                },
                vec![WorkspaceResourceRecord {
                    id: Uuid::now_v7(),
                    workspace_id: id,
                    path: "/work/ws".into(),
                    is_main: true,
                    position: 0,
                }],
            )
            .await
            .unwrap();
        for session in sessions {
            store.attach_session(id, *session).await.unwrap();
        }
        id
    }

    #[tokio::test]
    async fn workspaces_scope_requires_ids_and_matches_no_session() {
        let svc = service_with(vec![message(Uuid::now_v7(), "user", "needle", Utc::now())]);

        let mut q = query("needle");
        q.scope = Some(SearchScope::Workspaces {
            workspace_ids: None,
        });
        assert!(matches!(
            svc.search(Uuid::nil(), q).await.unwrap_err(),
            ServerError::InvalidRequest(_)
        ));

        let mut q = query("needle");
        q.scope = Some(SearchScope::Workspaces {
            workspace_ids: Some(Vec::new()),
        });
        let empty = svc.search(Uuid::nil(), q).await.unwrap();
        assert!(empty.matches.is_empty());
        assert!(empty.complete);
        assert!(!empty.has_more);

        let mut q = query("needle");
        q.scope = Some(SearchScope::Workspaces {
            workspace_ids: Some(vec![Uuid::now_v7()]),
        });
        let unassociated = svc.search(Uuid::nil(), q).await.unwrap();
        assert!(unassociated.matches.is_empty());
        assert!(unassociated.complete);
    }

    #[tokio::test]
    async fn workspaces_scope_filters_to_sessions_accounted_to_the_callers_workspaces() {
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let (s1, s2) = (Uuid::now_v7(), Uuid::now_v7());
        let workspaces = Arc::new(MockWorkspaceStore::default());
        let w1 = workspace_with_sessions(&workspaces, owner, &[s1]).await;
        let w2 = workspace_with_sessions(&workspaces, owner, &[s2]).await;
        let foreign = workspace_with_sessions(&workspaces, other, &[Uuid::now_v7()]).await;

        let svc = SearchService::with_embedder(
            Arc::new(MockSessionSearchStore::with_messages(vec![
                message(s1, "user", "needle one", Utc::now()).for_user(owner),
                message(s2, "user", "needle two", Utc::now()).for_user(owner),
            ])),
            Arc::new(DeterministicEmbedder),
        )
        .with_workspaces(workspaces.clone());

        let mut q = query("needle");
        q.scope = Some(SearchScope::Workspaces {
            workspace_ids: Some(vec![w1]),
        });
        let scoped = svc.search(owner, q).await.unwrap();
        assert_eq!(
            scoped
                .matches
                .iter()
                .map(|m| m.session_id)
                .collect::<Vec<_>>(),
            vec![s1]
        );

        // A foreign workspace id is ignored (never leaks its sessions).
        let mut q = query("needle");
        q.scope = Some(SearchScope::Workspaces {
            workspace_ids: Some(vec![foreign]),
        });
        assert!(svc.search(owner, q).await.unwrap().matches.is_empty());

        // Both caller workspaces widen the scope to both sessions.
        let mut q = query("needle");
        q.scope = Some(SearchScope::Workspaces {
            workspace_ids: Some(vec![w1, w2]),
        });
        let both = svc.search(owner, q).await.unwrap();
        assert_eq!(both.matches.len(), 2);
        assert!(both
            .matches
            .iter()
            .all(|m| m.session_id == s1 || m.session_id == s2));
    }
}
