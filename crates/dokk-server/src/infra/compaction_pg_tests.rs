#![allow(clippy::too_many_lines, clippy::assert_is_empty)]
use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::infra::compaction_pg::PgCompactionStore;
use crate::require_db;
use crate::store::{CompactionRecord, CompactionStore};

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

fn record(
    session_id: Uuid,
    created_at: DateTime<Utc>,
    range_start: Option<serde_json::Value>,
) -> CompactionRecord {
    CompactionRecord {
        id: Uuid::now_v7(),
        session_id,
        range_start,
        summary: "placeholder".into(),
        model: Some("aux-summarizer".into()),
        token_count: Some(42),
        created_at,
    }
}

#[tokio::test]
async fn pg_compaction_create_get_roundtrip_and_null_optionals() {
    let pool = connect(&require_db!()).await;
    let uid = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, uid).await;
    let session = Uuid::now_v7();
    insert_test_chat(&pool, session, uid).await;
    let store = PgCompactionStore::new(pool);

    let rec = record(
        session,
        Utc::now() - Duration::seconds(60),
        Some(json!({ "start": 0, "end": 9 })),
    );
    let created = store.create(rec.clone()).await.unwrap();
    assert_eq!(created.id, rec.id);
    assert_eq!(created.session_id, rec.session_id);
    assert_eq!(created.range_start, rec.range_start);
    assert_eq!(created.summary, rec.summary);
    assert_eq!(created.model.as_deref(), rec.model.as_deref());
    assert_eq!(created.token_count, rec.token_count);
    assert_eq!(
        created.created_at.timestamp_micros(),
        rec.created_at.timestamp_micros()
    );

    let found = store.get(rec.id).await.unwrap().unwrap();
    assert_eq!(found, created);
    assert!(store.get(Uuid::now_v7()).await.unwrap().is_none());

    let mut bare = record(session, Utc::now(), None);
    bare.model = None;
    bare.token_count = None;
    let created_bare = store.create(bare.clone()).await.unwrap();
    assert_eq!(created_bare.range_start, None);
    assert_eq!(created_bare.model, None);
    assert_eq!(created_bare.token_count, None);
    let found_bare = store.get(bare.id).await.unwrap().unwrap();
    assert_eq!(found_bare, created_bare);
}

#[tokio::test]
async fn pg_compaction_list_filters_session_and_orders_newest_first() {
    let pool = connect(&require_db!()).await;
    let uid = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, uid).await;
    let a = Uuid::now_v7();
    let b = Uuid::now_v7();
    insert_test_chat(&pool, a, uid).await;
    insert_test_chat(&pool, b, uid).await;
    let store = PgCompactionStore::new(pool);

    let base = Utc::now();
    let older = record(a, base - Duration::seconds(90), None);
    let newer = record(a, base - Duration::seconds(60), None);
    let other = record(b, base - Duration::seconds(30), None);
    for rec in [&older, &newer, &other] {
        store.create(rec.clone()).await.unwrap();
    }

    let listed = store.list(a).await.unwrap();
    assert_eq!(
        listed.iter().map(|r| r.id).collect::<Vec<_>>(),
        vec![newer.id, older.id]
    );
    let other_list = store.list(b).await.unwrap();
    assert_eq!(
        other_list.iter().map(|r| r.id).collect::<Vec<_>>(),
        vec![other.id]
    );
    assert!(store.list(Uuid::now_v7()).await.unwrap().is_empty());
}
