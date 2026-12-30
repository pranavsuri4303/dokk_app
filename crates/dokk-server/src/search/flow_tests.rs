//! Session-search service flow tests (mock store; no network).
#![allow(missing_docs, clippy::assert_is_empty)]

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::{DateTime, Duration, Utc};
    use serde_json::json;
    use uuid::Uuid;

    use crate::error::ServerError;
    use crate::infra::search_mocks::{MockSearchMessage, MockSessionSearchStore};
    use crate::infra::MockWorkspaceStore;
    use crate::knowledge::embedder::DeterministicEmbedder;
    use crate::store::{
        SearchHit, SessionSearchStore, WorkspaceRecord, WorkspaceResourceRecord, WorkspaceStore,
    };

    use super::super::service::{highlight_spans, SearchService, DEFAULT_LIMIT, MAX_LIMIT};
    use super::super::types::{SearchQuery, SearchResult, SearchScope};

    fn message(
        session_id: Uuid,
        title: Option<&str>,
        role: &str,
        content: &str,
        created_at: DateTime<Utc>,
    ) -> MockSearchMessage {
        MockSearchMessage::new(session_id, title, role, content, created_at)
    }

    fn service_with(messages: Vec<MockSearchMessage>) -> SearchService {
        SearchService::with_embedder(
            Arc::new(MockSessionSearchStore::with_messages(messages)),
            Arc::new(DeterministicEmbedder),
        )
    }

    fn query(q: &str) -> SearchQuery {
        SearchQuery {
            q: q.to_string(),
            scope: None,
            fields: None,
            limit: None,
        }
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

    fn ids(result: &SearchResult) -> Vec<Uuid> {
        result.matches.iter().map(|m| m.session_id).collect()
    }

    fn utf16_slice(text: &str, start: usize, end: usize) -> String {
        let units: Vec<u16> = text.encode_utf16().skip(start).take(end - start).collect();
        String::from_utf16(&units).unwrap()
    }

    #[tokio::test]
    async fn happy_path_returns_matches_complete_and_highlights() {
        let base = Utc::now();
        let prompt_session = Uuid::now_v7();
        let response_session = Uuid::now_v7();
        let svc = service_with(vec![
            message(
                prompt_session,
                Some("Deploy Plan"),
                "user",
                "deploy the pipeline now",
                base,
            ),
            message(
                response_session,
                None,
                "assistant",
                "the pipeline is green",
                base + Duration::seconds(10),
            ),
        ]);

        let result = svc
            .search(Uuid::nil(), query("  pipeline  "))
            .await
            .unwrap();
        assert!(!result.has_more);
        assert!(result.complete);
        assert!(result.progress.is_none());
        assert_eq!(ids(&result), vec![prompt_session, response_session]);
        assert_eq!(result.matches[0].kind, "prompt");
        assert_eq!(result.matches[0].title.as_deref(), Some("Deploy Plan"));
        assert_eq!(result.matches[0].excerpt, "deploy the pipeline now");
        assert!(result.matches[0].score > result.matches[1].score);
        assert_eq!(result.matches[1].kind, "response");
        assert_eq!(result.matches[1].title, None);
        for hit in &result.matches {
            assert_eq!(hit.highlights.len(), 1);
            let span = hit.highlights[0];
            assert_eq!(utf16_slice(&hit.excerpt, span.start, span.end), "pipeline");
        }
    }

    #[tokio::test]
    async fn has_more_reports_truncation_beyond_limit() {
        let base = Utc::now();
        let mut messages = Vec::new();
        let mut sessions = Vec::new();
        for i in 0..3 {
            let session = Uuid::now_v7();
            sessions.push(session);
            messages.push(message(
                session,
                None,
                "user",
                &format!("needle {i}"),
                base + Duration::seconds(i),
            ));
        }
        let svc = service_with(messages);

        let mut q = query("needle");
        q.limit = Some(2);
        let limited = svc.search(Uuid::nil(), q).await.unwrap();
        assert_eq!(limited.matches.len(), 2);
        assert!(limited.has_more);
        assert_eq!(ids(&limited), vec![sessions[2], sessions[1]]);

        let mut q = query("needle");
        q.limit = Some(3);
        let exact = svc.search(Uuid::nil(), q).await.unwrap();
        assert_eq!(exact.matches.len(), 3);
        assert!(!exact.has_more);
    }

    #[tokio::test]
    async fn default_limit_is_twenty() {
        let base = Utc::now();
        let messages: Vec<_> = (0..25)
            .map(|i| {
                message(
                    Uuid::now_v7(),
                    None,
                    "user",
                    &format!("needle {i}"),
                    base + Duration::seconds(i),
                )
            })
            .collect();
        let svc = service_with(messages);
        let result = svc.search(Uuid::nil(), query("needle")).await.unwrap();
        assert_eq!(
            result.matches.len(),
            usize::try_from(DEFAULT_LIMIT).unwrap()
        );
        assert!(result.has_more);
    }

    #[tokio::test]
    async fn invalid_queries_limits_and_fields_are_bad_requests() {
        let svc = service_with(vec![message(
            Uuid::now_v7(),
            None,
            "user",
            "needle",
            Utc::now(),
        )]);
        for bad in ["", "   ", "need\0le"] {
            let err = svc.search(Uuid::nil(), query(bad)).await.unwrap_err();
            assert!(matches!(err, ServerError::InvalidRequest(_)), "q={bad:?}");
        }
        for bad in [0, -1, MAX_LIMIT + 1] {
            let mut q = query("needle");
            q.limit = Some(bad);
            let err = svc.search(Uuid::nil(), q).await.unwrap_err();
            assert!(matches!(err, ServerError::InvalidRequest(_)), "limit={bad}");
        }
        let mut q = query("needle");
        q.fields = Some(Vec::new());
        assert!(matches!(
            svc.search(Uuid::nil(), q).await.unwrap_err(),
            ServerError::InvalidRequest(_)
        ));

        let mut q = query("needle");
        q.fields = Some(vec!["bogus".into()]);
        assert!(matches!(
            svc.search(Uuid::nil(), q).await.unwrap_err(),
            ServerError::InvalidRequest(_)
        ));

        let mut q = query("needle");
        q.limit = Some(MAX_LIMIT);
        let ok = svc.search(Uuid::nil(), q).await.unwrap();
        assert_eq!(ok.matches.len(), 1);
    }

    #[tokio::test]
    async fn fields_filter_to_indexed_kinds_and_ignore_unindexed() {
        let base = Utc::now();
        let prompt_session = Uuid::now_v7();
        let response_session = Uuid::now_v7();
        let tool_session = Uuid::now_v7();
        let title_session = Uuid::now_v7();
        let svc = service_with(vec![
            message(prompt_session, None, "user", "needle prompt", base),
            message(
                response_session,
                None,
                "assistant",
                "needle response",
                base + Duration::seconds(1),
            ),
            message(
                tool_session,
                None,
                "tool",
                "needle tool output",
                base + Duration::seconds(2),
            ),
            message(
                title_session,
                Some("needle only in title"),
                "user",
                "unrelated body",
                base + Duration::seconds(3),
            ),
        ]);

        let mut q = query("needle");
        q.fields = Some(vec!["title".into()]);
        let titles = svc.search(Uuid::nil(), q).await.unwrap();
        assert!(titles.matches.is_empty());
        assert!(!titles.has_more);
        assert!(titles.complete);

        let mut q = query("needle");
        q.fields = Some(vec!["prompt".into(), "tool-call".into()]);
        let prompts = svc.search(Uuid::nil(), q).await.unwrap();
        assert_eq!(ids(&prompts), vec![prompt_session]);
        assert_eq!(prompts.matches[0].kind, "prompt");

        let mut q = query("needle");
        q.fields = Some(vec!["response".into(), "tool-result".into()]);
        let others = svc.search(Uuid::nil(), q).await.unwrap();
        assert_eq!(ids(&others), vec![response_session, tool_session]);
        assert_eq!(others.matches[0].kind, "response");
        assert!(others.matches[0].score > others.matches[1].score);

        let mut q = query("needle");
        q.fields = Some(vec!["tool-result".into()]);
        let tools = svc.search(Uuid::nil(), q).await.unwrap();
        assert_eq!(ids(&tools), vec![tool_session]);
        assert_eq!(tools.matches[0].kind, "tool-result");
    }

    #[tokio::test]
    async fn filtered_fields_report_has_more_from_filtered_count() {
        let base = Utc::now();
        let mut messages = Vec::new();
        for i in 0..3 {
            messages.push(message(
                Uuid::now_v7(),
                None,
                "user",
                &format!("needle prompt {i}"),
                base + Duration::seconds(i),
            ));
            messages.push(message(
                Uuid::now_v7(),
                None,
                "assistant",
                &format!("needle response {i}"),
                base + Duration::seconds(i),
            ));
        }
        let svc = service_with(messages);
        let mut q = query("needle");
        q.fields = Some(vec!["prompt".into()]);
        q.limit = Some(2);
        let result = svc.search(Uuid::nil(), q).await.unwrap();
        assert_eq!(result.matches.len(), 2);
        assert!(result.has_more);
        assert!(result.matches.iter().all(|m| m.kind == "prompt"));
    }

    #[tokio::test]
    async fn session_scope_filters_hits_and_requires_session_id() {
        let base = Utc::now();
        let first = Uuid::now_v7();
        let second = Uuid::now_v7();
        let svc = service_with(vec![
            message(first, None, "user", "needle one", base),
            message(
                second,
                None,
                "user",
                "needle two",
                base + Duration::seconds(1),
            ),
        ]);

        let mut q = query("needle");
        q.scope = Some(SearchScope::Session {
            session_id: Some(first),
        });
        let scoped = svc.search(Uuid::nil(), q).await.unwrap();
        assert_eq!(ids(&scoped), vec![first]);
        assert!(!scoped.has_more);

        let mut q = query("needle");
        q.scope = Some(SearchScope::Session { session_id: None });
        assert!(matches!(
            svc.search(Uuid::nil(), q).await.unwrap_err(),
            ServerError::InvalidRequest(_)
        ));

        let mut q = query("needle");
        q.scope = Some(SearchScope::Global);
        let global = svc.search(Uuid::nil(), q).await.unwrap();
        assert_eq!(ids(&global), vec![second, first]);
    }

    #[tokio::test]
    async fn workspaces_scope_requires_ids_and_matches_no_session() {
        let svc = service_with(vec![message(
            Uuid::now_v7(),
            None,
            "user",
            "needle",
            Utc::now(),
        )]);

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
                message(s1, None, "user", "needle one", Utc::now()).for_user(owner),
                message(s2, None, "user", "needle two", Utc::now()).for_user(owner),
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

        // A foreign workspace id is ignored (never leaks its sessions); with
        // no caller-owned workspace left in scope the result is empty.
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

    #[tokio::test]
    async fn excerpts_are_bounded_and_highlights_use_utf16_offsets() {
        let content = format!(
            "🚀 deploy needle {} needle {}",
            "x ".repeat(120),
            "y ".repeat(40)
        );
        let svc = service_with(vec![message(
            Uuid::now_v7(),
            None,
            "user",
            &content,
            Utc::now(),
        )]);

        let result = svc.search(Uuid::nil(), query("needle")).await.unwrap();
        let hit = &result.matches[0];
        assert!(hit.excerpt.chars().count() <= 160, "{}", hit.excerpt);
        assert!(hit.excerpt.contains("needle"));
        let utf16_len = hit.excerpt.encode_utf16().count();
        assert!(!hit.highlights.is_empty());
        let mut previous_end = 0;
        for span in &hit.highlights {
            assert!(span.start >= previous_end);
            assert!(span.start < span.end);
            assert!(span.end <= utf16_len);
            assert_eq!(utf16_slice(&hit.excerpt, span.start, span.end), "needle");
            previous_end = span.end;
        }

        let excerpt = "🚀 needle then NEEDLE";
        let spans = highlight_spans(excerpt, "needle");
        assert_eq!(spans.len(), 2);
        assert_eq!(utf16_slice(excerpt, spans[0].start, spans[0].end), "needle");
        assert_eq!(utf16_slice(excerpt, spans[1].start, spans[1].end), "NEEDLE");
        assert!(spans[0].end <= spans[1].start);
    }

    struct FailingStore;

    #[async_trait::async_trait]
    impl SessionSearchStore for FailingStore {
        async fn search(
            &self,
            _user_id: Uuid,
            _query: &str,
            _limit: i64,
        ) -> Result<Vec<SearchHit>, ServerError> {
            Err(ServerError::Database("boom".into()))
        }

        async fn search_semantic(
            &self,
            _user_id: Uuid,
            _query_embedding: &[f32],
            _limit: i64,
        ) -> Result<Vec<SearchHit>, ServerError> {
            Ok(Vec::new())
        }

        async fn unembedded_messages(
            &self,
            _user_id: Uuid,
            _limit: i64,
        ) -> Result<Vec<crate::store::MessageToEmbed>, ServerError> {
            Ok(Vec::new())
        }

        async fn index_embeddings(
            &self,
            _rows: Vec<crate::store::NewMessageEmbedding>,
        ) -> Result<u64, ServerError> {
            Ok(0)
        }

        async fn embedding_coverage(&self, _user_id: Uuid) -> Result<(i64, i64), ServerError> {
            Ok((0, 0))
        }
    }

    #[tokio::test]
    async fn store_errors_propagate() {
        let svc =
            SearchService::with_embedder(Arc::new(FailingStore), Arc::new(DeterministicEmbedder));
        let err = svc.search(Uuid::nil(), query("needle")).await.unwrap_err();
        assert!(matches!(err, ServerError::Database(_)));
    }

    #[tokio::test]
    async fn http_search_requires_auth_and_only_returns_the_callers_sessions() {
        use crate::auth::flow_tests::{api_key, bearer_req, body_json, harness, send};
        use crate::knowledge::embedder::{install_test_embedder, DeterministicEmbedder};
        use axum::http::StatusCode;

        install_test_embedder(Arc::new(DeterministicEmbedder));
        let h = harness();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let visible = Uuid::now_v7();
        let hidden = Uuid::now_v7();
        let now = Utc::now();
        h.search
            .insert(message(visible, None, "user", "same needle", now).for_user(owner));
        h.search
            .insert(message(hidden, None, "user", "same needle", now).for_user(other));

        let unauthenticated = send(
            &h.app,
            crate::auth::flow_tests::json_req(
                "POST",
                "/api/v1/search/sessions",
                json!({"q":"needle"}),
            ),
        )
        .await;
        assert_eq!(unauthenticated.status(), StatusCode::UNAUTHORIZED);

        let key = api_key(&h, owner).await;
        let response = send(
            &h.app,
            bearer_req(
                "POST",
                "/api/v1/search/sessions",
                &key,
                Some(json!({"q":"needle"})),
            ),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = body_json(response).await;
        assert_eq!(body["matches"].as_array().unwrap().len(), 1);
        assert_eq!(body["matches"][0]["sessionId"], json!(visible));
    }
}
