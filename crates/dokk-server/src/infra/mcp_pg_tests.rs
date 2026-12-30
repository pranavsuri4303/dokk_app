#![allow(clippy::too_many_lines, clippy::assert_is_empty)]
use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::infra::mcp_pg::PgMcpServerStore;
use crate::require_db;
use crate::store::{McpServerPatch, McpServerRecord, McpServerStore};

async fn connect(url: &str) -> PgPool {
    crate::infra::migrated_test_pool(url).await
}

fn record(user_id: Uuid, created_at: DateTime<Utc>) -> McpServerRecord {
    McpServerRecord {
        id: Uuid::now_v7(),
        user_id,
        name: "filesystem".into(),
        transport: "stdio".into(),
        command: Some("mcp-server-fs".into()),
        args: Some(json!(["/data"])),
        env: Some(json!({"MCP_ENV": "test"})),
        cwd: Some("/tmp".into()),
        url: None,
        enabled: true,
        config: None,
        created_at,
        updated_at: created_at,
    }
}

#[tokio::test]
async fn pg_mcp_create_get_roundtrip_and_null_optionals() {
    let pool = connect(&require_db!()).await;
    let uid = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, uid).await;
    let store = PgMcpServerStore::new(pool);

    let rec = record(uid, Utc::now() - Duration::seconds(60));
    let created = store.create(rec.clone()).await.unwrap();
    assert_eq!(created.id, rec.id);
    assert_eq!(created.user_id, uid);
    assert_eq!(created.name, "filesystem");
    assert_eq!(created.transport, "stdio");
    assert_eq!(created.command.as_deref(), rec.command.as_deref());
    assert_eq!(created.args, rec.args);
    assert_eq!(created.env, rec.env);
    assert_eq!(created.cwd.as_deref(), rec.cwd.as_deref());
    assert_eq!(created.url, None);
    assert!(created.enabled);
    assert_eq!(
        created.created_at.timestamp_micros(),
        rec.created_at.timestamp_micros()
    );
    assert_eq!(
        created.updated_at.timestamp_micros(),
        rec.updated_at.timestamp_micros()
    );

    let found = store.get(rec.id, uid).await.unwrap().unwrap();
    assert_eq!(found, created);
    assert!(store.get(Uuid::now_v7(), uid).await.unwrap().is_none());

    let mut bare = record(uid, Utc::now());
    bare.command = None;
    bare.args = None;
    bare.env = None;
    bare.cwd = None;
    bare.config = Some(json!({"headers": {"X-Test": "1"}}));
    let created_bare = store.create(bare.clone()).await.unwrap();
    assert_eq!(created_bare.command, None);
    assert_eq!(created_bare.args, None);
    assert_eq!(created_bare.env, None);
    assert_eq!(created_bare.cwd, None);
    assert_eq!(created_bare.config, bare.config);
    let found_bare = store.get(bare.id, uid).await.unwrap().unwrap();
    assert_eq!(found_bare, created_bare);
}

#[tokio::test]
async fn pg_mcp_list_filters_user_and_orders_oldest_first() {
    let pool = connect(&require_db!()).await;
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, owner).await;
    crate::infra::insert_test_user(&pool, other).await;
    let store = PgMcpServerStore::new(pool);

    let base = Utc::now();
    let older = record(owner, base - Duration::seconds(90));
    let newer = record(owner, base - Duration::seconds(60));
    let other_rec = record(other, base - Duration::seconds(120));
    for rec in [&older, &newer, &other_rec] {
        store.create(rec.clone()).await.unwrap();
    }

    let listed = store.list(owner).await.unwrap();
    assert_eq!(
        listed.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec![older.id, newer.id]
    );
    let other_listed = store.list(other).await.unwrap();
    assert_eq!(
        other_listed.iter().map(|s| s.id).collect::<Vec<_>>(),
        vec![other_rec.id]
    );
    assert!(store.list(Uuid::now_v7()).await.unwrap().is_empty());
}

#[tokio::test]
async fn pg_mcp_update_applies_only_present_fields() {
    let pool = connect(&require_db!()).await;
    let uid = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, uid).await;
    let store = PgMcpServerStore::new(pool);

    let rec = record(uid, Utc::now() - Duration::seconds(60));
    store.create(rec.clone()).await.unwrap();

    let updated = store
        .update(
            rec.id,
            uid,
            McpServerPatch {
                name: Some("renamed".into()),
                enabled: Some(false),
                config: Some(json!({"toolLoading": "on-demand"})),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(updated.name, "renamed");
    assert!(!updated.enabled);
    assert_eq!(updated.config, Some(json!({"toolLoading": "on-demand"})));
    assert_eq!(updated.transport, rec.transport);
    assert_eq!(updated.command, rec.command);
    assert_eq!(updated.args, rec.args);
    assert_eq!(
        updated.created_at.timestamp_micros(),
        rec.created_at.timestamp_micros()
    );
    assert!(updated.updated_at >= rec.updated_at);

    assert!(matches!(
        store
            .update(Uuid::now_v7(), uid, McpServerPatch::default())
            .await,
        Err(crate::error::ServerError::NotFound(_))
    ));
}

#[tokio::test]
async fn pg_mcp_delete_and_ownership_isolation() {
    let pool = connect(&require_db!()).await;
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, owner).await;
    crate::infra::insert_test_user(&pool, other).await;
    let store = PgMcpServerStore::new(pool);

    let rec = record(owner, Utc::now() - Duration::seconds(60));
    store.create(rec.clone()).await.unwrap();

    assert!(store.list(other).await.unwrap().is_empty());
    assert!(store.get(rec.id, other).await.unwrap().is_none());
    assert!(!store.delete(rec.id, other).await.unwrap());
    assert!(matches!(
        store
            .update(
                rec.id,
                other,
                McpServerPatch {
                    name: Some("hijacked".into()),
                    ..Default::default()
                }
            )
            .await,
        Err(crate::error::ServerError::NotFound(_))
    ));

    assert_eq!(store.list(owner).await.unwrap().len(), 1);
    assert!(store.delete(rec.id, owner).await.unwrap());
    assert!(!store.delete(rec.id, owner).await.unwrap());
    assert!(store.get(rec.id, owner).await.unwrap().is_none());
}
