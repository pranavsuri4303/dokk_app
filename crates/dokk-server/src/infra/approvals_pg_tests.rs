#![allow(clippy::too_many_lines, clippy::assert_is_empty)]
use chrono::{DateTime, Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::infra::approvals_pg::PgApprovalStore;
use crate::require_db;
use crate::store::{ApprovalRecord, ApprovalStore};

async fn connect(url: &str) -> PgPool {
    crate::infra::migrated_test_pool(url).await
}

async fn insert_test_chat(pool: &PgPool, chat_id: Uuid, user_id: Uuid) {
    sqlx::query(
        "INSERT INTO chats (id, user_id, title, created_at, updated_at) VALUES ($1, $2, $3, now(), now())",
    )
    .bind(chat_id)
    .bind(user_id)
    .bind("PG Test Chat")
    .execute(pool)
    .await
    .expect("insert test chat");
}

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
async fn pg_approval_create_get_roundtrip_and_null_optionals() {
    let pool = connect(&require_db!()).await;
    let uid = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, uid).await;
    let session = Uuid::now_v7();
    insert_test_chat(&pool, session, uid).await;
    let store = PgApprovalStore::new(pool);

    let rec = record(uid, session, Utc::now() - Duration::seconds(60));
    let created = store.create_approval(rec.clone()).await.unwrap();
    assert_eq!(created.id, rec.id);
    assert_eq!(created.session_id, rec.session_id);
    assert_eq!(created.turn_id, rec.turn_id);
    assert_eq!(created.call_id.as_deref(), rec.call_id.as_deref());
    assert_eq!(created.user_id, uid);
    assert_eq!(created.tool_name, "shell");
    assert_eq!(created.subject.as_deref(), rec.subject.as_deref());
    assert_eq!(created.state_token.as_deref(), rec.state_token.as_deref());
    assert_eq!(created.status, "pending");
    assert!(created.decided_at.is_none());
    assert!(created.decided_by.is_none());
    assert_eq!(
        created.expires_at.map(|t| t.timestamp_micros()),
        rec.expires_at.map(|t| t.timestamp_micros())
    );
    assert_eq!(
        created.created_at.timestamp_micros(),
        rec.created_at.timestamp_micros()
    );
    assert_eq!(
        created.updated_at.timestamp_micros(),
        rec.updated_at.timestamp_micros()
    );

    let found = store.get_approval(rec.id).await.unwrap().unwrap();
    assert_eq!(found, created);
    assert!(store.get_approval(Uuid::now_v7()).await.unwrap().is_none());

    let mut bare = record(uid, session, Utc::now());
    bare.turn_id = None;
    bare.call_id = None;
    bare.subject = None;
    bare.state_token = None;
    bare.expires_at = None;
    let created_bare = store.create_approval(bare.clone()).await.unwrap();
    assert_eq!(created_bare.turn_id, None);
    assert_eq!(created_bare.call_id, None);
    assert_eq!(created_bare.subject, None);
    assert_eq!(created_bare.state_token, None);
    assert_eq!(created_bare.expires_at, None);
    let found_bare = store.get_approval(bare.id).await.unwrap().unwrap();
    assert_eq!(found_bare, created_bare);
}

#[tokio::test]
async fn pg_approval_list_pending_filters_user_status_and_orders_oldest_first() {
    let pool = connect(&require_db!()).await;
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, owner).await;
    crate::infra::insert_test_user(&pool, other).await;
    let session = Uuid::now_v7();
    let other_session = Uuid::now_v7();
    insert_test_chat(&pool, session, owner).await;
    insert_test_chat(&pool, other_session, other).await;
    let store = PgApprovalStore::new(pool);

    let base = Utc::now();
    let older = record(owner, session, base - Duration::seconds(90));
    let newer = record(owner, session, base - Duration::seconds(60));
    let decided = record(owner, session, base - Duration::seconds(30));
    let other_pending = record(other, other_session, base - Duration::seconds(120));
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
async fn pg_approval_decide_is_single_use() {
    let pool = connect(&require_db!()).await;
    let owner = Uuid::now_v7();
    let approver = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, owner).await;
    crate::infra::insert_test_user(&pool, approver).await;
    let session = Uuid::now_v7();
    insert_test_chat(&pool, session, owner).await;
    let store = PgApprovalStore::new(pool);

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
    assert!(decided.updated_at >= decided_at);
    assert_eq!(
        decided.created_at.timestamp_micros(),
        rec.created_at.timestamp_micros()
    );
    assert_eq!(
        decided.expires_at.map(|t| t.timestamp_micros()),
        rec.expires_at.map(|t| t.timestamp_micros())
    );
    assert_eq!(decided.tool_name, rec.tool_name);
    assert_eq!(decided.state_token.as_deref(), rec.state_token.as_deref());

    // The SQL guard `AND status = 'pending'` makes a second answer a no-op:
    // no row is returned and the first decision is left untouched.
    let second = store
        .decide_approval(rec.id, "rejected", owner)
        .await
        .unwrap();
    assert!(second.is_none());
    let stored = store.get_approval(rec.id).await.unwrap().unwrap();
    assert_eq!(stored.status, "allowed");
    assert_eq!(stored.decided_by, Some(approver));
    assert_eq!(stored.decided_at, Some(decided_at));
    assert_eq!(stored.updated_at, decided.updated_at);
    assert!(store.list_pending(owner).await.unwrap().is_empty());
    assert!(store
        .decide_approval(Uuid::now_v7(), "allowed", approver)
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn pg_approval_cancel_withdraws_only_pending_and_is_single_use() {
    let pool = connect(&require_db!()).await;
    let owner = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, owner).await;
    let session = Uuid::now_v7();
    insert_test_chat(&pool, session, owner).await;
    let store = PgApprovalStore::new(pool);

    let rec = record(owner, session, Utc::now() - Duration::seconds(60));
    store.create_approval(rec.clone()).await.unwrap();
    let cancelled = store.cancel_approval(rec.id).await.unwrap().unwrap();
    assert_eq!(cancelled.status, "cancelled");
    assert!(cancelled.decided_by.is_none());
    let cancelled_at = cancelled.decided_at.expect("decided_at set");
    assert!(cancelled_at > rec.created_at);
    assert!(cancelled.updated_at >= cancelled_at);
    assert_eq!(
        cancelled.created_at.timestamp_micros(),
        rec.created_at.timestamp_micros()
    );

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
    assert_eq!(stored.updated_at, cancelled.updated_at);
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
async fn pg_approval_ownership_isolation() {
    let pool = connect(&require_db!()).await;
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, owner).await;
    crate::infra::insert_test_user(&pool, other).await;
    let session = Uuid::now_v7();
    let other_session = Uuid::now_v7();
    insert_test_chat(&pool, session, owner).await;
    insert_test_chat(&pool, other_session, other).await;
    let store = PgApprovalStore::new(pool);

    let owner_rec = record(owner, session, Utc::now() - Duration::seconds(60));
    let other_rec = record(other, other_session, Utc::now() - Duration::seconds(30));
    store.create_approval(owner_rec.clone()).await.unwrap();
    store.create_approval(other_rec.clone()).await.unwrap();

    let other_pending = store.list_pending(other).await.unwrap();
    assert_eq!(
        other_pending.iter().map(|a| a.id).collect::<Vec<_>>(),
        vec![other_rec.id]
    );
    let owner_pending = store.list_pending(owner).await.unwrap();
    assert_eq!(
        owner_pending.iter().map(|a| a.id).collect::<Vec<_>>(),
        vec![owner_rec.id]
    );

    // `get_approval` is keyed by id only; the handler compares this
    // `user_id` with the caller before deciding or cancelling.
    let found = store.get_approval(owner_rec.id).await.unwrap().unwrap();
    assert_eq!(found.user_id, owner);
    assert_ne!(found.user_id, other);
}
