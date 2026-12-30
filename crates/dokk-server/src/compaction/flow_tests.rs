//! Compaction-service flow tests (mock stores; no network).
#![allow(missing_docs, clippy::assert_is_empty)]

#[cfg(test)]
mod tests {
    use serde_json::json;
    use std::sync::Arc;
    use uuid::Uuid;

    use crate::aux_models::service::AuxModelService;
    use crate::infra::{
        MockAuxModelStore, MockChatStore, MockCompactionStore, MockConfigStore, MockMessageStore,
        MockModelStore,
    };
    use crate::store::{ChatRecord, ChatStore, MessageRecord, MessageStore};

    use super::super::service::CompactionService;
    use super::super::summarizer::Summarizer;
    use super::super::types::summary_view;

    fn summarizer() -> Summarizer {
        Summarizer::new(
            Arc::new(MockModelStore::default()),
            AuxModelService::with_catalog(
                Arc::new(MockAuxModelStore::default()),
                Arc::new(MockConfigStore::default()),
                Arc::new(MockModelStore::default()),
            ),
            None,
            None,
        )
    }

    fn service() -> (CompactionService, Arc<MockMessageStore>, Arc<MockChatStore>) {
        let store = Arc::new(MockCompactionStore::default());
        let messages = Arc::new(MockMessageStore::default());
        let chats = Arc::new(MockChatStore::default());
        (
            CompactionService::new(store, messages.clone(), chats.clone(), summarizer()),
            messages,
            chats,
        )
    }

    async fn insert_chat(chats: &MockChatStore, session: Uuid, owner: Uuid) {
        chats
            .create_chat(ChatRecord {
                id: session,
                user_id: owner,
                title: None,
                chat: serde_json::json!({}),
                current_message_id: None,
                folder_id: None,
                share_id: None,
                archived_at: None,
                meta: None,
                created_at: chrono::Utc::now(),
                updated_at: chrono::Utc::now(),
            })
            .await
            .unwrap();
    }

    fn message(chat_id: Uuid, seq: u8) -> MessageRecord {
        MessageRecord {
            id: Uuid::now_v7(),
            chat_id,
            user_id: None,
            parent_id: None,
            role: "user".into(),
            content: Some(serde_json::json!({ "text": format!("m{seq}") })),
            output: None,
            model_id: None,
            files: None,
            sources: None,
            meta: None,
            usage: None,
            error: None,
            status_history: None,
            done: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        }
    }

    #[tokio::test]
    async fn compact_now_reads_messages_and_persists_summary() {
        let (svc, messages, chats) = service();
        let session = Uuid::now_v7();
        let owner = Uuid::now_v7();
        insert_chat(&chats, session, owner).await;
        for i in 0..3 {
            messages.insert_message(message(session, i)).await;
        }

        let record = svc.compact_now(owner, session).await.unwrap();
        assert_eq!(record.session_id, session);
        assert!(record.summary.contains("3 raw message(s)"));
        assert!(record.summary.contains("shadowed"));
        // 3 messages render as "user: m0..2" (24 chars) -> 6 tokens.
        assert_eq!(record.token_count, Some(6));
        assert_eq!(record.range_start, Some(json!({ "start": 0, "end": 2 })));
        assert!(record.model.is_none());

        let last = svc.last_summary(owner, session).await.unwrap().unwrap();
        assert_eq!(last.id, record.id);
        let view = summary_view(&last);
        assert_eq!(view.token_count, Some(6));
        assert_eq!(view.replaced_range, Some(json!({ "start": 0, "end": 2 })));
        assert!(view.model.is_none());
        assert!(view.omitted_seqs.is_empty());
    }

    #[tokio::test]
    async fn compact_now_is_non_destructive_and_replayable() {
        let (svc, messages, chats) = service();
        let session = Uuid::now_v7();
        let owner = Uuid::now_v7();
        insert_chat(&chats, session, owner).await;
        messages.insert_message(message(session, 0)).await;

        let first = svc.compact_now(owner, session).await.unwrap();
        // Non-destructive invariant: the raw history is untouched by a run.
        assert_eq!(messages.list_messages(session).await.unwrap().len(), 1);

        let second = svc.compact_now(owner, session).await.unwrap();
        assert_ne!(first.id, second.id);
        let last = svc.last_summary(owner, session).await.unwrap().unwrap();
        // `list` returns newest first, so the last summary is the second run.
        assert_eq!(last.id, second.id);
    }

    #[tokio::test]
    async fn last_summary_is_none_before_any_compaction() {
        let (svc, _messages, chats) = service();
        let session = Uuid::now_v7();
        let owner = Uuid::now_v7();
        insert_chat(&chats, session, owner).await;
        assert!(svc.last_summary(owner, session).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn compactions_are_scoped_per_session() {
        let (svc, messages, chats) = service();
        let a = Uuid::now_v7();
        let b = Uuid::now_v7();
        let owner = Uuid::now_v7();
        insert_chat(&chats, a, owner).await;
        insert_chat(&chats, b, owner).await;
        messages.insert_message(message(a, 0)).await;
        messages.insert_message(message(b, 0)).await;
        messages.insert_message(message(b, 1)).await;

        svc.compact_now(owner, a).await.unwrap();
        svc.compact_now(owner, b).await.unwrap();

        assert_eq!(
            svc.last_summary(owner, a)
                .await
                .unwrap()
                .unwrap()
                .token_count,
            Some(2)
        );
        assert_eq!(
            svc.last_summary(owner, b)
                .await
                .unwrap()
                .unwrap()
                .token_count,
            Some(4)
        );
    }

    #[tokio::test]
    async fn compaction_rejects_sessions_owned_by_another_user() {
        let (svc, _messages, chats) = service();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let session = Uuid::now_v7();
        insert_chat(&chats, session, owner).await;

        assert!(matches!(
            svc.compact_now(other, session).await,
            Err(crate::error::ServerError::NotFound(_))
        ));
        assert!(matches!(
            svc.last_summary(other, session).await,
            Err(crate::error::ServerError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn http_compaction_requires_auth_and_checks_session_ownership() {
        use crate::auth::flow_tests::{api_key, bearer_req, body_json, harness, send};
        use axum::http::StatusCode;

        let h = harness();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let session = Uuid::now_v7();
        h.chats
            .create_chat(ChatRecord {
                id: session,
                user_id: owner,
                title: None,
                chat: json!({}),
                current_message_id: None,
                folder_id: None,
                share_id: None,
                archived_at: None,
                meta: None,
                created_at: chrono::Utc::now(),
                updated_at: chrono::Utc::now(),
            })
            .await
            .unwrap();
        h.messages.insert_message(message(session, 0)).await;

        let path = format!("/api/v1/sessions/{session}/compact");
        let key = api_key(&h, other).await;
        let denied = send(&h.app, bearer_req("POST", &path, &key, Some(json!({})))).await;
        assert_eq!(denied.status(), StatusCode::NOT_FOUND);

        let owner_key = api_key(&h, owner).await;
        let accepted = send(
            &h.app,
            bearer_req("POST", &path, &owner_key, Some(json!({}))),
        )
        .await;
        assert_eq!(accepted.status(), StatusCode::ACCEPTED);
        let body = body_json(accepted).await;
        assert_eq!(body["status"], "succeeded");
        // No provider configured in the harness -> deterministic fallback.
        assert_eq!(body["lastSummary"]["model"], serde_json::Value::Null);
        assert_eq!(
            body["lastSummary"]["replacedRange"],
            json!({ "start": 0, "end": 0 })
        );
        assert!(body["lastSummary"]["tokenCount"].as_i64().unwrap() > 0);

        let summary_path = format!("/api/v1/sessions/{session}/compaction");
        let summary = send(&h.app, bearer_req("GET", &summary_path, &owner_key, None)).await;
        assert_eq!(summary.status(), StatusCode::OK);
        assert_eq!(body_json(summary).await["status"], "succeeded");
    }
}
