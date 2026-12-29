//! Approval-service flow tests (mock store; no network).
#![allow(missing_docs, clippy::assert_is_empty)]

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use uuid::Uuid;

    use crate::infra::{MockApprovalStore, MockRealtimeHandle};

    use super::super::service::{ApprovalService, ALLOWED_ONCE, REJECTED};

    fn service() -> ApprovalService {
        let store = Arc::new(MockApprovalStore::default());
        let realtime = Arc::new(MockRealtimeHandle::default());
        ApprovalService::new(store, realtime)
    }

    #[tokio::test]
    async fn create_list_decide_happy_path() {
        let svc = service();
        let (owner, session) = (Uuid::now_v7(), Uuid::now_v7());

        let created = svc
            .request(
                session,
                None,
                Some("call-1".into()),
                owner,
                "bash",
                Some("run rm".into()),
                None,
            )
            .await
            .unwrap();
        assert_eq!(created.status, "pending");

        let pending = svc.list_pending(owner).await.unwrap();
        assert_eq!(pending.len(), 1);

        let decided = svc.decide(created.id, ALLOWED_ONCE, owner).await.unwrap();
        assert_eq!(decided.status, "allowed");
        assert!(svc.list_pending(owner).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn decide_is_single_use() {
        let svc = service();
        let (owner, session) = (Uuid::now_v7(), Uuid::now_v7());
        let created = svc
            .request(session, None, None, owner, "bash", None, None)
            .await
            .unwrap();

        assert!(svc.decide(created.id, ALLOWED_ONCE, owner).await.is_ok());
        let err = svc.decide(created.id, REJECTED, owner).await.unwrap_err();
        assert!(matches!(err, crate::error::ServerError::Conflict(_)));
    }

    #[tokio::test]
    async fn non_owner_decide_is_forbidden() {
        let svc = service();
        let (owner, other, session) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        let created = svc
            .request(session, None, None, owner, "bash", None, None)
            .await
            .unwrap();

        let err = svc
            .decide(created.id, ALLOWED_ONCE, other)
            .await
            .unwrap_err();
        assert!(matches!(err, crate::error::ServerError::Forbidden(_)));
    }

    #[tokio::test]
    async fn invalid_outcome_is_bad_request() {
        let svc = service();
        let (owner, session) = (Uuid::now_v7(), Uuid::now_v7());
        let created = svc
            .request(session, None, None, owner, "bash", None, None)
            .await
            .unwrap();

        let err = svc.decide(created.id, "maybe", owner).await.unwrap_err();
        assert!(matches!(err, crate::error::ServerError::InvalidRequest(_)));
    }

    #[tokio::test]
    async fn cancel_then_decide_is_conflict() {
        let svc = service();
        let (owner, session) = (Uuid::now_v7(), Uuid::now_v7());
        let created = svc
            .request(session, None, None, owner, "bash", None, None)
            .await
            .unwrap();

        let cancelled = svc.cancel(created.id, owner).await.unwrap();
        assert_eq!(cancelled.status, "cancelled");
        let err = svc
            .decide(created.id, ALLOWED_ONCE, owner)
            .await
            .unwrap_err();
        assert!(matches!(err, crate::error::ServerError::Conflict(_)));
    }
}
