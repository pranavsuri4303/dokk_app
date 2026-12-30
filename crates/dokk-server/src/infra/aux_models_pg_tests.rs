#![allow(clippy::too_many_lines, clippy::assert_is_empty)]
use chrono::{Duration, Utc};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::infra::aux_models_pg::PgAuxModelStore;
use crate::require_db;
use crate::store::AuxModelStore;

async fn connect(url: &str) -> PgPool {
    crate::infra::migrated_test_pool(url).await
}

#[tokio::test]
async fn pg_aux_model_upsert_get_roundtrip_and_empty_default_route() {
    let pool = connect(&require_db!()).await;
    let uid = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, uid).await;
    let store = PgAuxModelStore::new(pool);
    let before = Utc::now() - Duration::minutes(1);

    let route = json!({"provider": "openai", "model": "gpt-4.1-mini"});
    let created = store
        .upsert(uid, "session-title", route.clone(), Some("high"))
        .await
        .unwrap();
    assert_eq!(created.user_id, uid);
    assert_eq!(created.task, "session-title");
    assert_eq!(created.model_route, route);
    assert_eq!(created.effort.as_deref(), Some("high"));
    assert!(created.updated_at >= before);

    let found = store.get(uid, "session-title").await.unwrap().unwrap();
    assert_eq!(found, created);
    assert!(store.get(uid, "translation").await.unwrap().is_none());
    assert!(store
        .get(Uuid::now_v7(), "session-title")
        .await
        .unwrap()
        .is_none());

    // A symbolic route round-trips unchanged.
    let symbolic = store
        .upsert(uid, "auto-review", json!("primary"), None)
        .await
        .unwrap();
    assert_eq!(symbolic.model_route, json!("primary"));
    assert_eq!(symbolic.effort, None);
    assert_eq!(
        store.get(uid, "auto-review").await.unwrap().unwrap(),
        symbolic
    );

    // `{}` + no effort follows the task's declared defaults on the same row.
    let defaulted = store
        .upsert(uid, "session-title", json!({}), None)
        .await
        .unwrap();
    assert_eq!(defaulted.id, created.id);
    assert_eq!(defaulted.model_route, json!({}));
    assert_eq!(defaulted.effort, None);
    assert_eq!(
        store.get(uid, "session-title").await.unwrap(),
        Some(defaulted)
    );
}

#[tokio::test]
async fn pg_aux_model_upsert_overwrites_single_row_per_user_task() {
    let pool = connect(&require_db!()).await;
    let uid = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, uid).await;
    let store = PgAuxModelStore::new(pool.clone());

    let first = store
        .upsert(uid, "translation", json!("auxiliary"), Some("low"))
        .await
        .unwrap();
    let pinned = json!({"provider": "anthropic", "model": "claude-haiku"});
    let second = store
        .upsert(uid, "translation", pinned.clone(), Some("high"))
        .await
        .unwrap();
    assert_eq!(second.id, first.id);
    assert_eq!(second.user_id, uid);
    assert_eq!(second.task, "translation");
    assert_eq!(second.model_route, pinned);
    assert_eq!(second.effort.as_deref(), Some("high"));
    assert!(second.updated_at >= first.updated_at);

    let rows = store.list(uid).await.unwrap();
    assert_eq!(rows, vec![second.clone()]);
    let count: (i64,) = sqlx::query_as(
        "SELECT count(*) FROM aux_model_prefs WHERE user_id = $1 AND task = 'translation'",
    )
    .bind(uid)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count.0, 1);
    assert_eq!(store.get(uid, "translation").await.unwrap(), Some(second));
    assert!(store.list(Uuid::now_v7()).await.unwrap().is_empty());
}

#[tokio::test]
async fn pg_aux_model_list_scopes_user_and_orders_by_task() {
    let pool = connect(&require_db!()).await;
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, owner).await;
    crate::infra::insert_test_user(&pool, other).await;
    let store = PgAuxModelStore::new(pool);

    // Inserted out of declaration order to prove the store's `task` ordering.
    let translation = store
        .upsert(owner, "translation", json!("primary"), Some("lowest"))
        .await
        .unwrap();
    let title = store
        .upsert(owner, "session-title", json!("auxiliary"), None)
        .await
        .unwrap();
    let other_review = store
        .upsert(
            other,
            "auto-review",
            json!({"provider": "openai", "model": "gpt-4.1"}),
            None,
        )
        .await
        .unwrap();
    let other_title = store
        .upsert(other, "session-title", json!({}), Some("medium"))
        .await
        .unwrap();

    let owner_rows = store.list(owner).await.unwrap();
    assert_eq!(
        owner_rows
            .iter()
            .map(|record| record.task.as_str())
            .collect::<Vec<_>>(),
        vec!["session-title", "translation"]
    );
    assert_eq!(owner_rows, vec![title, translation]);

    let other_rows = store.list(other).await.unwrap();
    assert_eq!(
        other_rows
            .iter()
            .map(|record| record.task.as_str())
            .collect::<Vec<_>>(),
        vec!["auto-review", "session-title"]
    );
    assert_eq!(other_rows, vec![other_review, other_title]);
    assert!(store.list(Uuid::now_v7()).await.unwrap().is_empty());
}
