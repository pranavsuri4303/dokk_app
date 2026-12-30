//! Mock workspace-store tests (no network, no database).
#![allow(missing_docs, clippy::assert_is_empty)]

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::infra::MockWorkspaceStore;
use crate::store::workspaces::SessionAttachOutcome;
use crate::store::{WorkspaceRecord, WorkspaceResourceRecord, WorkspaceStore};

fn workspace(user_id: Uuid, title: &str, created_at: DateTime<Utc>) -> WorkspaceRecord {
    WorkspaceRecord {
        id: Uuid::now_v7(),
        user_id,
        title: title.into(),
        created_at,
        updated_at: created_at,
    }
}

fn resource(workspace_id: Uuid, path: &str, position: i32) -> WorkspaceResourceRecord {
    WorkspaceResourceRecord {
        id: Uuid::now_v7(),
        workspace_id,
        path: path.into(),
        is_main: position == 0,
        position,
    }
}

#[tokio::test]
async fn mock_workspace_create_get_list_keeps_registry_order_and_ownership() {
    let store = MockWorkspaceStore::default();
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    let base = Utc::now();

    let older = workspace(owner, "older", base - Duration::seconds(30));
    let newer = workspace(owner, "newer", base - Duration::seconds(10));
    let foreign = workspace(other, "foreign", base - Duration::seconds(5));

    // Caller-supplied flags are normalized: only the first resource is main.
    let older_res = vec![
        WorkspaceResourceRecord {
            is_main: false,
            position: 7,
            ..resource(older.id, "/work/older", 0)
        },
        WorkspaceResourceRecord {
            is_main: true,
            position: 9,
            ..resource(older.id, "/work/extra", 1)
        },
    ];
    let (created, stored_res) = store.create(older.clone(), older_res).await.unwrap();
    assert_eq!(created, older);
    assert_eq!(stored_res.len(), 2);
    assert!(stored_res[0].is_main);
    assert_eq!(stored_res[0].position, 0);
    assert_eq!(stored_res[0].path, "/work/older");
    assert!(!stored_res[1].is_main);
    assert_eq!(stored_res[1].position, 1);
    assert_eq!(stored_res[1].path, "/work/extra");

    store
        .create(newer.clone(), vec![resource(newer.id, "/work/newer", 0)])
        .await
        .unwrap();
    store
        .create(
            foreign.clone(),
            vec![resource(foreign.id, "/work/foreign", 0)],
        )
        .await
        .unwrap();

    let listed = store.list(owner).await.unwrap();
    assert_eq!(
        listed.iter().map(|(r, _)| r.id).collect::<Vec<_>>(),
        vec![newer.id, older.id]
    );
    assert_eq!(listed[1].1.len(), 2);
    assert_eq!(
        listed[0]
            .1
            .iter()
            .map(|r| r.path.as_str())
            .collect::<Vec<_>>(),
        vec!["/work/newer"]
    );

    let other_list = store.list(other).await.unwrap();
    assert_eq!(
        other_list.iter().map(|(r, _)| r.id).collect::<Vec<_>>(),
        vec![foreign.id]
    );
    assert!(store.list(Uuid::now_v7()).await.unwrap().is_empty());

    let found = store.get(older.id, owner).await.unwrap().unwrap();
    assert_eq!(found.0, older);
    assert_eq!(found.1, stored_res);
    assert!(store.get(older.id, other).await.unwrap().is_none());
    assert!(store.get(Uuid::now_v7(), owner).await.unwrap().is_none());
}

#[tokio::test]
async fn mock_workspace_rename_updates_only_owner_and_keeps_created_at() {
    let store = MockWorkspaceStore::default();
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    let created_at = Utc::now() - Duration::seconds(60);
    let rec = workspace(owner, "original", created_at);
    store
        .create(rec.clone(), vec![resource(rec.id, "/work/a", 0)])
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
    assert_eq!(renamed.title, "renamed");
    assert_eq!(renamed.created_at, created_at);
    assert!(renamed.updated_at >= created_at);
    assert_eq!(store.get(rec.id, owner).await.unwrap().unwrap().0, renamed);

    assert!(store
        .rename(Uuid::now_v7(), owner, "missing")
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn mock_workspace_set_resources_replaces_ordered_list_main_first() {
    let store = MockWorkspaceStore::default();
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    let rec = workspace(owner, "proj", Utc::now() - Duration::seconds(30));
    store
        .create(
            rec.clone(),
            vec![
                resource(rec.id, "/work/a", 0),
                resource(rec.id, "/work/b", 1),
            ],
        )
        .await
        .unwrap();

    let replacement = vec![
        resource(rec.id, "/work/c", 5),
        resource(rec.id, "/work/a", 5),
        resource(rec.id, "/work/d", 5),
    ];
    assert!(store
        .set_resources(rec.id, other, replacement.clone())
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        store.get(rec.id, owner).await.unwrap().unwrap().1.len(),
        2,
        "non-owner replacement must not write"
    );

    let (updated, resources) = store
        .set_resources(rec.id, owner, replacement)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated.id, rec.id);
    assert_eq!(updated.created_at, rec.created_at);
    assert!(updated.updated_at >= rec.created_at);
    assert_eq!(
        resources
            .iter()
            .map(|r| r.path.as_str())
            .collect::<Vec<_>>(),
        vec!["/work/c", "/work/a", "/work/d"]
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
    assert_eq!(
        store.get(rec.id, owner).await.unwrap().unwrap().1,
        resources
    );

    assert!(store
        .set_resources(
            Uuid::now_v7(),
            owner,
            vec![resource(Uuid::now_v7(), "/x", 0)]
        )
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn mock_workspace_delete_is_idempotent_and_owner_scoped() {
    let store = MockWorkspaceStore::default();
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    let rec = workspace(owner, "proj", Utc::now());
    store
        .create(rec.clone(), vec![resource(rec.id, "/work/a", 0)])
        .await
        .unwrap();

    assert!(!store.delete(rec.id, other).await.unwrap());
    assert!(store.get(rec.id, owner).await.unwrap().is_some());

    assert!(store.delete(rec.id, owner).await.unwrap());
    assert!(store.get(rec.id, owner).await.unwrap().is_none());
    assert!(store.list(owner).await.unwrap().is_empty());
    assert!(!store.delete(rec.id, owner).await.unwrap());
    assert!(!store.delete(Uuid::now_v7(), owner).await.unwrap());
}

#[tokio::test]
async fn mock_workspace_sessions_prepend_keep_order_and_reject_another_owner() {
    let store = MockWorkspaceStore::default();
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    let base = Utc::now() - Duration::seconds(30);
    let first = workspace(owner, "first", base);
    let second = workspace(other, "second", base + Duration::seconds(5));
    store
        .create(first.clone(), vec![resource(first.id, "/work/first", 0)])
        .await
        .unwrap();
    store
        .create(second.clone(), vec![resource(second.id, "/work/second", 0)])
        .await
        .unwrap();
    let s1 = Uuid::now_v7();
    let s2 = Uuid::now_v7();

    assert!(store.list_session_ids(first.id).await.unwrap().is_empty());
    assert_eq!(
        store.attach_session(first.id, s1).await.unwrap(),
        SessionAttachOutcome::Attached
    );
    let after_first = store.get(first.id, owner).await.unwrap().unwrap().0;
    assert!(after_first.updated_at > base);
    assert_eq!(
        store.attach_session(first.id, s2).await.unwrap(),
        SessionAttachOutcome::Attached
    );
    // Newest attachment is prepended.
    assert_eq!(
        store.list_session_ids(first.id).await.unwrap(),
        vec![s2, s1]
    );
    let before_noop = store.get(first.id, owner).await.unwrap().unwrap().0;
    assert_eq!(
        store.attach_session(first.id, s1).await.unwrap(),
        SessionAttachOutcome::Attached
    );
    assert_eq!(
        store.list_session_ids(first.id).await.unwrap(),
        vec![s2, s1]
    );
    assert_eq!(
        store
            .get(first.id, owner)
            .await
            .unwrap()
            .unwrap()
            .0
            .updated_at,
        before_noop.updated_at
    );

    // A session another workspace accounts stays there.
    assert_eq!(
        store.attach_session(second.id, s1).await.unwrap(),
        SessionAttachOutcome::OwnedElsewhere(first.id)
    );
    assert!(store.list_session_ids(second.id).await.unwrap().is_empty());
    assert_eq!(
        store.list_session_ids(first.id).await.unwrap(),
        vec![s2, s1]
    );
    assert_eq!(
        store
            .get(second.id, other)
            .await
            .unwrap()
            .unwrap()
            .0
            .updated_at,
        second.updated_at
    );

    // Detach only removes from the named workspace and is idempotent.
    assert!(!store.detach_session(second.id, s1).await.unwrap());
    assert!(store.detach_session(first.id, s1).await.unwrap());
    assert!(!store.detach_session(first.id, s1).await.unwrap());
    assert_eq!(store.list_session_ids(first.id).await.unwrap(), vec![s2]);
    assert_eq!(
        store.attach_session(second.id, s1).await.unwrap(),
        SessionAttachOutcome::Attached
    );
    assert_eq!(store.list_session_ids(second.id).await.unwrap(), vec![s1]);
    assert_eq!(store.list_session_ids(first.id).await.unwrap(), vec![s2]);
    assert!(store
        .attach_session(Uuid::now_v7(), Uuid::now_v7())
        .await
        .unwrap_err()
        .to_string()
        .contains("workspace not found"));
}
