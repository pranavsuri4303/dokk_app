#![allow(clippy::too_many_lines, clippy::assert_is_empty)]
use chrono::{DateTime, Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::infra::workspaces_pg::PgWorkspaceStore;
use crate::require_db;
use crate::store::workspaces::SessionAttachOutcome;
use crate::store::{WorkspaceRecord, WorkspaceResourceRecord, WorkspaceStore};

async fn connect(url: &str) -> PgPool {
    crate::infra::migrated_test_pool(url).await
}

fn record(user_id: Uuid, title: &str, created_at: DateTime<Utc>) -> WorkspaceRecord {
    WorkspaceRecord {
        id: Uuid::now_v7(),
        user_id,
        title: title.into(),
        created_at,
        updated_at: created_at,
    }
}

fn resource(
    workspace_id: Uuid,
    path: &str,
    position: i32,
    is_main: bool,
) -> WorkspaceResourceRecord {
    WorkspaceResourceRecord {
        id: Uuid::now_v7(),
        workspace_id,
        path: path.into(),
        is_main,
        position,
    }
}

async fn resource_count(pool: &PgPool, workspace_id: Uuid) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM workspace_resources WHERE workspace_id = $1")
        .bind(workspace_id)
        .fetch_one(pool)
        .await
        .expect("count workspace resources")
}

async fn insert_chat(pool: &PgPool, user_id: Uuid, created_at: DateTime<Utc>) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO chats (id, user_id, created_at, updated_at) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(user_id)
        .bind(created_at)
        .bind(created_at)
        .execute(pool)
        .await
        .expect("insert test chat");
    id
}

async fn session_count(pool: &PgPool, workspace_id: Uuid) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM workspace_sessions WHERE workspace_id = $1")
        .bind(workspace_id)
        .fetch_one(pool)
        .await
        .expect("count workspace sessions")
}

#[tokio::test]
async fn pg_workspace_create_get_list_roundtrip_and_registry_order() {
    let pool = connect(&require_db!()).await;
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, owner).await;
    crate::infra::insert_test_user(&pool, other).await;
    let store = PgWorkspaceStore::new(pool.clone());
    let base = Utc::now();

    let older = record(owner, "older", base - Duration::seconds(30));
    let older_resources = vec![
        resource(older.id, "/work/pg-older", 9, false),
        resource(older.id, "/work/pg-extra", 9, false),
    ];
    let (created, stored_resources) = store.create(older.clone(), older_resources).await.unwrap();
    assert_eq!(created.id, older.id);
    assert_eq!(created.user_id, owner);
    assert_eq!(created.title, "older");
    assert_eq!(
        created.created_at.timestamp_micros(),
        older.created_at.timestamp_micros()
    );
    assert_eq!(
        created.updated_at.timestamp_micros(),
        older.updated_at.timestamp_micros()
    );
    assert_eq!(stored_resources.len(), 2);
    assert_eq!(stored_resources[0].path, "/work/pg-older");
    assert!(stored_resources[0].is_main);
    assert_eq!(stored_resources[0].position, 0);
    assert_eq!(stored_resources[0].workspace_id, older.id);
    assert_eq!(stored_resources[1].path, "/work/pg-extra");
    assert!(!stored_resources[1].is_main);
    assert_eq!(stored_resources[1].position, 1);

    let newer = record(owner, "newer", base - Duration::seconds(10));
    let (_, newer_resources) = store
        .create(
            newer.clone(),
            vec![resource(newer.id, "/work/pg-newer", 0, true)],
        )
        .await
        .unwrap();
    let foreign = record(other, "foreign", base - Duration::seconds(5));
    store
        .create(
            foreign.clone(),
            vec![resource(foreign.id, "/work/pg-foreign", 0, true)],
        )
        .await
        .unwrap();

    // Registry order is newest-first; each folder carries its own ordered resources.
    let listed = store.list(owner).await.unwrap();
    assert_eq!(
        listed.iter().map(|(r, _)| r.id).collect::<Vec<_>>(),
        vec![newer.id, older.id]
    );
    assert_eq!(listed[1].1, stored_resources);
    assert_eq!(listed[0].1, newer_resources);

    let found = store.get(older.id, owner).await.unwrap().unwrap();
    assert_eq!(found.0, created);
    assert_eq!(found.1, stored_resources);
    assert!(store.get(older.id, other).await.unwrap().is_none());
    assert!(store.get(Uuid::now_v7(), owner).await.unwrap().is_none());

    let other_list = store.list(other).await.unwrap();
    assert_eq!(
        other_list.iter().map(|(r, _)| r.id).collect::<Vec<_>>(),
        vec![foreign.id]
    );
    assert!(store.list(Uuid::now_v7()).await.unwrap().is_empty());
}

#[tokio::test]
async fn pg_workspace_rename_is_owner_scoped() {
    let pool = connect(&require_db!()).await;
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, owner).await;
    crate::infra::insert_test_user(&pool, other).await;
    let store = PgWorkspaceStore::new(pool);
    let created_at = Utc::now() - Duration::seconds(60);

    let rec = record(owner, "original", created_at);
    store
        .create(rec.clone(), vec![resource(rec.id, "/work/pg-a", 0, true)])
        .await
        .unwrap();

    assert!(store
        .rename(rec.id, other, "hijacked")
        .await
        .unwrap()
        .is_none());
    let stored = store.get(rec.id, owner).await.unwrap().unwrap().0;
    assert_eq!(stored.title, "original");

    let renamed = store
        .rename(rec.id, owner, "renamed")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(renamed.id, rec.id);
    assert_eq!(renamed.title, "renamed");
    assert_eq!(
        renamed.created_at.timestamp_micros(),
        rec.created_at.timestamp_micros()
    );
    assert!(renamed.updated_at >= created_at);
    assert_eq!(store.get(rec.id, owner).await.unwrap().unwrap().0, renamed);

    assert!(store
        .rename(Uuid::now_v7(), owner, "missing")
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn pg_workspace_set_resources_replaces_ordered_list_main_first() {
    let pool = connect(&require_db!()).await;
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, owner).await;
    crate::infra::insert_test_user(&pool, other).await;
    let store = PgWorkspaceStore::new(pool.clone());

    let rec = record(owner, "proj", Utc::now() - Duration::seconds(30));
    store
        .create(
            rec.clone(),
            vec![
                resource(rec.id, "/work/pg-a", 0, true),
                resource(rec.id, "/work/pg-b", 1, false),
            ],
        )
        .await
        .unwrap();

    let replacement = vec![
        resource(rec.id, "/work/pg-c", 5, false),
        resource(rec.id, "/work/pg-a", 5, false),
        resource(rec.id, "/work/pg-d", 5, false),
    ];
    assert!(store
        .set_resources(rec.id, other, replacement.clone())
        .await
        .unwrap()
        .is_none());
    let unchanged = store.get(rec.id, owner).await.unwrap().unwrap();
    assert_eq!(
        unchanged
            .1
            .iter()
            .map(|r| r.path.as_str())
            .collect::<Vec<_>>(),
        vec!["/work/pg-a", "/work/pg-b"]
    );

    let (updated, resources) = store
        .set_resources(rec.id, owner, replacement)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated.id, rec.id);
    assert_eq!(updated.title, "proj");
    assert_eq!(
        updated.created_at.timestamp_micros(),
        rec.created_at.timestamp_micros()
    );
    assert!(updated.updated_at >= rec.created_at);
    assert_eq!(
        resources
            .iter()
            .map(|r| r.path.as_str())
            .collect::<Vec<_>>(),
        vec!["/work/pg-c", "/work/pg-a", "/work/pg-d"]
    );
    assert_eq!(
        resources.iter().map(|r| r.position).collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
    assert_eq!(
        resources.iter().map(|r| r.is_main).collect::<Vec<_>>(),
        vec![true, false, false]
    );
    assert!(resources.iter().all(|r| r.workspace_id == rec.id));
    assert_eq!(resource_count(&pool, rec.id).await, 3);

    let fetched = store.get(rec.id, owner).await.unwrap().unwrap();
    assert_eq!(fetched.1, resources);
    assert!(store
        .set_resources(
            Uuid::now_v7(),
            owner,
            vec![resource(Uuid::now_v7(), "/x", 0, true)]
        )
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn pg_workspace_delete_cascades_resources_and_is_owner_scoped() {
    let pool = connect(&require_db!()).await;
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, owner).await;
    crate::infra::insert_test_user(&pool, other).await;
    let store = PgWorkspaceStore::new(pool.clone());

    let rec = record(owner, "proj", Utc::now());
    store
        .create(
            rec.clone(),
            vec![
                resource(rec.id, "/work/pg-a", 0, true),
                resource(rec.id, "/work/pg-b", 1, false),
            ],
        )
        .await
        .unwrap();
    assert_eq!(resource_count(&pool, rec.id).await, 2);

    assert!(!store.delete(rec.id, other).await.unwrap());
    assert!(store.get(rec.id, owner).await.unwrap().is_some());
    assert_eq!(resource_count(&pool, rec.id).await, 2);

    assert!(store.delete(rec.id, owner).await.unwrap());
    assert!(store.get(rec.id, owner).await.unwrap().is_none());
    assert_eq!(resource_count(&pool, rec.id).await, 0);
    assert!(store.list(owner).await.unwrap().is_empty());
    assert!(!store.delete(rec.id, owner).await.unwrap());
    assert!(!store.delete(Uuid::now_v7(), owner).await.unwrap());
}

#[tokio::test]
async fn pg_workspace_sessions_attach_prepend_conflict_detach_and_order() {
    let pool = connect(&require_db!()).await;
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, owner).await;
    crate::infra::insert_test_user(&pool, other).await;
    let store = PgWorkspaceStore::new(pool.clone());
    let base = Utc::now();

    let ws_a = record(owner, "a", base - Duration::seconds(30));
    let ws_b = record(other, "b", base - Duration::seconds(20));
    store
        .create(ws_a.clone(), vec![resource(ws_a.id, "/work/pg-a", 0, true)])
        .await
        .unwrap();
    store
        .create(ws_b.clone(), vec![resource(ws_b.id, "/work/pg-b", 0, true)])
        .await
        .unwrap();
    let s1 = insert_chat(&pool, owner, base - Duration::seconds(10)).await;
    let s2 = insert_chat(&pool, owner, base - Duration::seconds(5)).await;

    assert!(store.list_session_ids(ws_a.id).await.unwrap().is_empty());
    let before_attach = store.get(ws_a.id, owner).await.unwrap().unwrap().0;
    assert_eq!(
        store.attach_session(ws_a.id, s1).await.unwrap(),
        SessionAttachOutcome::Attached
    );
    let after_first = store.get(ws_a.id, owner).await.unwrap().unwrap().0;
    assert!(
        after_first.updated_at > before_attach.updated_at,
        "a real attach advances the workspace updated_at"
    );
    assert_eq!(
        store.attach_session(ws_a.id, s2).await.unwrap(),
        SessionAttachOutcome::Attached
    );
    // Newest attachment is prepended.
    assert_eq!(store.list_session_ids(ws_a.id).await.unwrap(), vec![s2, s1]);

    let steady = store.get(ws_a.id, owner).await.unwrap().unwrap().0;
    assert_eq!(
        store.attach_session(ws_a.id, s1).await.unwrap(),
        SessionAttachOutcome::Attached
    );
    assert_eq!(store.list_session_ids(ws_a.id).await.unwrap(), vec![s2, s1]);
    assert_eq!(
        store
            .get(ws_a.id, owner)
            .await
            .unwrap()
            .unwrap()
            .0
            .updated_at,
        steady.updated_at,
        "re-attaching to the same workspace writes nothing"
    );

    assert_eq!(
        store.attach_session(ws_b.id, s1).await.unwrap(),
        SessionAttachOutcome::OwnedElsewhere(ws_a.id)
    );
    assert!(store.list_session_ids(ws_b.id).await.unwrap().is_empty());
    assert_eq!(store.list_session_ids(ws_a.id).await.unwrap(), vec![s2, s1]);
    assert_eq!(
        store
            .get(ws_b.id, other)
            .await
            .unwrap()
            .unwrap()
            .0
            .updated_at
            .timestamp_micros(),
        ws_b.updated_at.timestamp_micros(),
        "a refused attach writes nothing"
    );

    assert!(!store.detach_session(ws_b.id, s1).await.unwrap());
    let before_detach = store.get(ws_a.id, owner).await.unwrap().unwrap().0;
    assert!(store.detach_session(ws_a.id, s1).await.unwrap());
    assert!(!store.detach_session(ws_a.id, s1).await.unwrap());
    assert_eq!(store.list_session_ids(ws_a.id).await.unwrap(), vec![s2]);
    assert!(
        store
            .get(ws_a.id, owner)
            .await
            .unwrap()
            .unwrap()
            .0
            .updated_at
            > before_detach.updated_at,
        "a real detach advances the workspace updated_at"
    );

    let ws_b_before = store.get(ws_b.id, other).await.unwrap().unwrap().0;
    assert_eq!(
        store.attach_session(ws_b.id, s1).await.unwrap(),
        SessionAttachOutcome::Attached
    );
    assert_eq!(store.list_session_ids(ws_b.id).await.unwrap(), vec![s1]);
    assert_eq!(store.list_session_ids(ws_a.id).await.unwrap(), vec![s2]);
    assert!(
        store
            .get(ws_b.id, other)
            .await
            .unwrap()
            .unwrap()
            .0
            .updated_at
            > ws_b_before.updated_at,
        "a detached session can be accounted by another workspace"
    );

    // The sessions FK rejects an unknown chat.
    assert!(store.attach_session(ws_a.id, Uuid::now_v7()).await.is_err());
    assert_eq!(session_count(&pool, ws_a.id).await, 1);
}

#[tokio::test]
async fn pg_workspace_sessions_cascade_on_workspace_and_chat_delete() {
    let pool = connect(&require_db!()).await;
    let owner = Uuid::now_v7();
    crate::infra::insert_test_user(&pool, owner).await;
    let store = PgWorkspaceStore::new(pool.clone());
    let base = Utc::now();

    let ws = record(owner, "doomed", base - Duration::seconds(10));
    store
        .create(
            ws.clone(),
            vec![resource(ws.id, "/work/pg-doomed", 0, true)],
        )
        .await
        .unwrap();
    let s1 = insert_chat(&pool, owner, base - Duration::seconds(5)).await;
    let s2 = insert_chat(&pool, owner, base).await;
    store.attach_session(ws.id, s1).await.unwrap();
    store.attach_session(ws.id, s2).await.unwrap();
    assert_eq!(session_count(&pool, ws.id).await, 2);

    // Deleting a chat drops only its association.
    sqlx::query("DELETE FROM chats WHERE id = $1")
        .bind(s1)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(store.list_session_ids(ws.id).await.unwrap(), vec![s2]);
    assert_eq!(session_count(&pool, ws.id).await, 1);

    // Deleting the workspace drops its associations; the chat row survives.
    assert!(store.delete(ws.id, owner).await.unwrap());
    let remaining = sqlx::query_scalar::<_, i64>(
        "SELECT count(*) FROM workspace_sessions WHERE session_id = $1",
    )
    .bind(s2)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(remaining, 0);
    let chat_exists = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM chats WHERE id = $1")
        .bind(s2)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(chat_exists, 1);
}
