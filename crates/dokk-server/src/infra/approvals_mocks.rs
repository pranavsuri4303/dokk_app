#![allow(missing_docs, clippy::assert_is_empty)]
use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Mutex;
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::{ApprovalRecord, ApprovalStore};

#[derive(Debug, Default)]
pub struct MockApprovalStore {
    approvals: Mutex<HashMap<Uuid, ApprovalRecord>>,
}

#[async_trait]
impl ApprovalStore for MockApprovalStore {
    async fn create_approval(
        &self,
        approval: ApprovalRecord,
    ) -> Result<ApprovalRecord, ServerError> {
        self.approvals
            .lock()
            .unwrap()
            .insert(approval.id, approval.clone());
        Ok(approval)
    }

    async fn get_approval(&self, id: Uuid) -> Result<Option<ApprovalRecord>, ServerError> {
        Ok(self.approvals.lock().unwrap().get(&id).cloned())
    }

    async fn list_pending(&self, user_id: Uuid) -> Result<Vec<ApprovalRecord>, ServerError> {
        let mut pending: Vec<_> = self
            .approvals
            .lock()
            .unwrap()
            .values()
            .filter(|a| a.user_id == user_id && a.status == "pending")
            .cloned()
            .collect();
        pending.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.id.cmp(&b.id)));
        Ok(pending)
    }

    async fn decide_approval(
        &self,
        id: Uuid,
        status: &str,
        decided_by: Uuid,
    ) -> Result<Option<ApprovalRecord>, ServerError> {
        let mut approvals = self.approvals.lock().unwrap();
        let Some(approval) = approvals.get_mut(&id) else {
            return Ok(None);
        };
        if approval.status != "pending" {
            return Ok(None);
        }
        let now = Utc::now();
        status.clone_into(&mut approval.status);
        approval.decided_at = Some(now);
        approval.decided_by = Some(decided_by);
        approval.updated_at = now;
        Ok(Some(approval.clone()))
    }

    async fn cancel_approval(&self, id: Uuid) -> Result<Option<ApprovalRecord>, ServerError> {
        let mut approvals = self.approvals.lock().unwrap();
        let Some(approval) = approvals.get_mut(&id) else {
            return Ok(None);
        };
        if approval.status != "pending" {
            return Ok(None);
        }
        let now = Utc::now();
        "cancelled".clone_into(&mut approval.status);
        approval.decided_at = Some(now);
        approval.updated_at = now;
        Ok(Some(approval.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Duration};

    fn record(user_id: Uuid, session_id: Uuid, created_at: DateTime<Utc>) -> ApprovalRecord {
        ApprovalRecord {
            id: Uuid::now_v7(),
            session_id,
            turn_id: Some(Uuid::now_v7()),
            call_id: Some("call-1".into()),
            user_id,
            tool_name: "shell".into(),
            subject: Some("Run echo".into()),
            state_token: Some("v1".into()),
            status: "pending".into(),
            decided_at: None,
            decided_by: None,
            expires_at: Some(created_at + Duration::minutes(5)),
            created_at,
            updated_at: created_at,
        }
    }

    #[tokio::test]
    async fn mock_approval_create_get_roundtrip() {
        let store = MockApprovalStore::default();
        let user = Uuid::now_v7();
        let session = Uuid::now_v7();
        let rec = record(user, session, Utc::now() - Duration::seconds(30));

        let created = store.create_approval(rec.clone()).await.unwrap();
        assert_eq!(created, rec);

        let found = store.get_approval(rec.id).await.unwrap().unwrap();
        assert_eq!(found, rec);
        assert_eq!(found.status, "pending");
        assert!(found.decided_at.is_none());
        assert!(found.decided_by.is_none());

        assert!(store.get_approval(Uuid::now_v7()).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn mock_approval_list_pending_filters_user_status_and_orders_oldest_first() {
        let store = MockApprovalStore::default();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let session = Uuid::now_v7();
        let base = Utc::now();

        let older = record(owner, session, base - Duration::seconds(90));
        let newer = record(owner, session, base - Duration::seconds(60));
        let decided = record(owner, session, base - Duration::seconds(30));
        let other_pending = record(other, session, base - Duration::seconds(120));
        for rec in [&older, &newer, &decided, &other_pending] {
            store.create_approval(rec.clone()).await.unwrap();
        }
        let rejected = store
            .decide_approval(decided.id, "rejected", owner)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(rejected.status, "rejected");

        let pending = store.list_pending(owner).await.unwrap();
        assert_eq!(
            pending.iter().map(|a| a.id).collect::<Vec<_>>(),
            vec![older.id, newer.id]
        );
        let other_list = store.list_pending(other).await.unwrap();
        assert_eq!(
            other_list.iter().map(|a| a.id).collect::<Vec<_>>(),
            vec![other_pending.id]
        );
        assert!(store.list_pending(Uuid::now_v7()).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn mock_approval_decide_is_single_use() {
        let store = MockApprovalStore::default();
        let owner = Uuid::now_v7();
        let approver = Uuid::now_v7();
        let session = Uuid::now_v7();
        let rec = record(owner, session, Utc::now() - Duration::seconds(60));
        store.create_approval(rec.clone()).await.unwrap();

        let decided = store
            .decide_approval(rec.id, "allowed", approver)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(decided.status, "allowed");
        assert_eq!(decided.decided_by, Some(approver));
        let decided_at = decided.decided_at.expect("decided_at set");
        assert!(decided_at >= rec.created_at);
        assert_eq!(decided.updated_at, decided_at);
        assert_eq!(decided.created_at, rec.created_at);
        assert_eq!(decided.tool_name, rec.tool_name);
        assert_eq!(decided.state_token, rec.state_token);

        // A second answer to the same id is refused and leaves the first
        // decision untouched (single-use).
        let second = store
            .decide_approval(rec.id, "rejected", owner)
            .await
            .unwrap();
        assert!(second.is_none());
        let stored = store.get_approval(rec.id).await.unwrap().unwrap();
        assert_eq!(stored.status, "allowed");
        assert_eq!(stored.decided_by, Some(approver));
        assert_eq!(stored.decided_at, Some(decided_at));

        assert!(store
            .decide_approval(Uuid::now_v7(), "allowed", approver)
            .await
            .unwrap()
            .is_none());
        assert!(store.list_pending(owner).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn mock_approval_cancel_withdraws_only_pending_and_is_single_use() {
        let store = MockApprovalStore::default();
        let owner = Uuid::now_v7();
        let session = Uuid::now_v7();
        let rec = record(owner, session, Utc::now() - Duration::seconds(60));
        store.create_approval(rec.clone()).await.unwrap();

        let cancelled = store.cancel_approval(rec.id).await.unwrap().unwrap();
        assert_eq!(cancelled.status, "cancelled");
        assert!(cancelled.decided_by.is_none());
        let cancelled_at = cancelled.decided_at.expect("decided_at set");
        assert!(cancelled_at > rec.created_at);
        assert_eq!(cancelled.updated_at, cancelled_at);
        assert_eq!(cancelled.created_at, rec.created_at);

        assert!(store.cancel_approval(rec.id).await.unwrap().is_none());
        assert!(store
            .decide_approval(rec.id, "allowed", owner)
            .await
            .unwrap()
            .is_none());
        let stored = store.get_approval(rec.id).await.unwrap().unwrap();
        assert_eq!(stored.status, "cancelled");
        assert!(stored.decided_by.is_none());
        assert_eq!(stored.decided_at, Some(cancelled_at));
        assert!(store.list_pending(owner).await.unwrap().is_empty());

        // A decided approval cannot be withdrawn afterwards either.
        let decided_rec = record(owner, session, Utc::now() - Duration::seconds(30));
        store.create_approval(decided_rec.clone()).await.unwrap();
        store
            .decide_approval(decided_rec.id, "allowed", owner)
            .await
            .unwrap()
            .unwrap();
        assert!(store
            .cancel_approval(decided_rec.id)
            .await
            .unwrap()
            .is_none());
        let stored = store.get_approval(decided_rec.id).await.unwrap().unwrap();
        assert_eq!(stored.status, "allowed");

        assert!(store
            .cancel_approval(Uuid::now_v7())
            .await
            .unwrap()
            .is_none());
    }

    #[tokio::test]
    async fn mock_approval_ownership_isolation() {
        let store = MockApprovalStore::default();
        let owner = Uuid::now_v7();
        let other = Uuid::now_v7();
        let session = Uuid::now_v7();
        let rec = record(owner, session, Utc::now() - Duration::seconds(60));
        store.create_approval(rec.clone()).await.unwrap();

        assert!(store.list_pending(other).await.unwrap().is_empty());
        let owner_pending = store.list_pending(owner).await.unwrap();
        assert_eq!(owner_pending.len(), 1);
        assert_eq!(owner_pending[0].user_id, owner);

        // `get_approval` is keyed by id only; the handler compares this
        // `user_id` with the caller before deciding or cancelling.
        let found = store.get_approval(rec.id).await.unwrap().unwrap();
        assert_eq!(found.user_id, owner);
        assert_ne!(found.user_id, other);
    }
}
