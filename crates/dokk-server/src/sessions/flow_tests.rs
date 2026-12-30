//! Session event-log read service flow tests (mock stores; no network).
#![allow(missing_docs, clippy::assert_is_empty)]

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::Utc;
    use serde_json::json;
    use uuid::Uuid;

    use crate::error::ServerError;
    use crate::infra::{MockChatStore, MockEventLogStore};
    use crate::store::{ChatRecord, ChatStore, EventLogStore};

    use super::super::service::SessionEventsService;

    fn service() -> (
        SessionEventsService,
        Arc<MockChatStore>,
        Arc<MockEventLogStore>,
    ) {
        let chats = Arc::new(MockChatStore::default());
        let events = Arc::new(MockEventLogStore::default());
        (
            SessionEventsService::new(chats.clone(), events.clone()),
            chats,
            events,
        )
    }

    async fn insert_chat(chats: &MockChatStore, id: Uuid, owner: Uuid) {
        chats
            .create_chat(ChatRecord {
                id,
                user_id: owner,
                title: Some("Session".into()),
                chat: json!({}),
                current_message_id: None,
                folder_id: None,
                share_id: None,
                archived_at: None,
                meta: None,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn owner_reads_events_in_seq_order_and_curses_forward() {
        let (svc, chats, events) = service();
        let owner = Uuid::now_v7();
        let session = Uuid::now_v7();
        insert_chat(&chats, session, owner).await;
        events
            .append_event(session, "tool/call", json!({"calls": [{"id": "c1"}]}))
            .await
            .unwrap();
        events
            .append_event(session, "tool/result", json!({"call_id": "c1"}))
            .await
            .unwrap();
        events
            .append_event(session, "turn/end", json!({"reason": "done"}))
            .await
            .unwrap();

        let all = svc.list(owner, session, None).await.unwrap();
        assert_eq!(
            all.events.iter().map(|e| e.seq).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert_eq!(
            all.events
                .iter()
                .map(|e| e.kind.as_str())
                .collect::<Vec<_>>(),
            vec!["tool/call", "tool/result", "turn/end"]
        );
        assert_eq!(all.next_seq, Some(2));
        assert!(all.events.iter().all(|e| e.session_id == session));
        assert_eq!(all.events[0].payload, json!({"calls": [{"id": "c1"}]}));

        let after_zero = svc.list(owner, session, Some(0)).await.unwrap();
        assert_eq!(
            after_zero.events.iter().map(|e| e.seq).collect::<Vec<_>>(),
            vec![1, 2]
        );
        assert_eq!(after_zero.next_seq, Some(2));

        let at_end = svc.list(owner, session, Some(2)).await.unwrap();
        assert!(at_end.events.is_empty());
        assert_eq!(at_end.next_seq, Some(2));

        let beyond = svc.list(owner, session, Some(9)).await.unwrap();
        assert!(beyond.events.is_empty());
        assert_eq!(beyond.next_seq, Some(9));
    }

    #[tokio::test]
    async fn empty_log_returns_no_events_and_null_next_seq() {
        let (svc, chats, _events) = service();
        let owner = Uuid::now_v7();
        let session = Uuid::now_v7();
        insert_chat(&chats, session, owner).await;
        let view = svc.list(owner, session, None).await.unwrap();
        assert!(view.events.is_empty());
        assert_eq!(view.next_seq, None);
    }

    #[tokio::test]
    async fn unknown_session_and_other_users_session_are_not_found() {
        let (svc, chats, events) = service();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let session = Uuid::now_v7();
        insert_chat(&chats, session, owner).await;
        events
            .append_event(session, "tool/call", json!({}))
            .await
            .unwrap();

        let foreign = svc.list(other, session, None).await.unwrap_err();
        assert!(matches!(foreign, ServerError::NotFound(_)));

        let missing = svc.list(owner, Uuid::now_v7(), None).await.unwrap_err();
        assert!(matches!(missing, ServerError::NotFound(_)));
    }

    #[tokio::test]
    async fn negative_after_seq_is_an_invalid_request() {
        let (svc, chats, _events) = service();
        let owner = Uuid::now_v7();
        let session = Uuid::now_v7();
        insert_chat(&chats, session, owner).await;
        let err = svc.list(owner, session, Some(-1)).await.unwrap_err();
        assert!(matches!(err, ServerError::InvalidRequest(_)));
    }
}
