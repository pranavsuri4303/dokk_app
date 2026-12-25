#![allow(clippy::assert_is_empty, clippy::too_many_lines)]
use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

use crate::infra::groups_pg::{PgAccessGrantStore, PgGroupStore};
use crate::store::{AccessGrantInput, AccessGrantStore, GroupRecord, GroupStore, GroupUpdate};

fn grp(id: Uuid, owner: Uuid, parent: Option<Uuid>, name: &str) -> GroupRecord {
    let now = Utc::now();
    GroupRecord {
        id,
        parent_group_id: parent,
        user_id: owner,
        name: name.into(),
        description: String::new(),
        permissions: None,
        created_at: now,
        updated_at: now,
    }
}

fn grant(principal_type: &str, principal_id: &str, permission: &str) -> AccessGrantInput {
    AccessGrantInput {
        principal_type: principal_type.into(),
        principal_id: principal_id.into(),
        permission: permission.into(),
    }
}

#[tokio::test]
async fn pg_group_crud_membership_and_delete() {
    let pool = PgPool::connect(&crate::require_db!()).await.unwrap();
    let store = PgGroupStore::new(pool.clone());
    let (owner, member) = (Uuid::now_v7(), Uuid::now_v7());
    crate::infra::insert_test_user(&pool, owner).await;
    crate::infra::insert_test_user(&pool, member).await;
    let (root, mid, leaf) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    for (id, parent, name) in [
        (root, None, "Root"),
        (mid, Some(root), "Mid"),
        (leaf, Some(mid), "Leaf"),
    ] {
        store
            .create_group(grp(id, owner, parent, name))
            .await
            .unwrap();
    }
    store.add_members(leaf, &[member, member]).await.unwrap();
    assert_eq!(store.member_count(leaf).await.unwrap(), 1);
    assert_eq!(store.member_count(root).await.unwrap(), 0);
    assert_eq!(store.list_groups(Some(member)).await.unwrap().len(), 3);
    assert!(store.list_groups(Some(owner)).await.unwrap().is_empty());
    assert!(store.user_is_member(root, member).await.unwrap());
    assert!(!store.user_is_member(leaf, owner).await.unwrap());
    let patch = GroupUpdate {
        name: "Middle".into(),
        description: "d".into(),
        parent_group_id: None,
        permissions: Some(serde_json::json!({"k": true})),
    };
    let updated = store.update_group(mid, patch).await.unwrap();
    assert_eq!(updated.name, "Middle");
    assert_eq!(updated.permissions.unwrap()["k"], true);
    let unknown = GroupUpdate {
        name: "x".into(),
        description: String::new(),
        parent_group_id: None,
        permissions: None,
    };
    assert!(store.update_group(Uuid::now_v7(), unknown).await.is_err());
    let ancestors = store.ancestor_ids(leaf).await.unwrap();
    assert_eq!(ancestors.len(), 3);
    assert!(ancestors.contains(&root));
    assert!(store.delete_group(mid).await.unwrap());
    assert!(!store.delete_group(mid).await.unwrap());
    assert_eq!(
        store
            .get_group(leaf)
            .await
            .unwrap()
            .unwrap()
            .parent_group_id,
        Some(root)
    );
    assert!(store.list_member_ids(mid).await.unwrap().is_empty());
}

#[tokio::test]
async fn pg_group_members_add_remove() {
    let pool = PgPool::connect(&crate::require_db!()).await.unwrap();
    let store = PgGroupStore::new(pool.clone());
    let (owner, a, b) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    for u in [owner, a, b] {
        crate::infra::insert_test_user(&pool, u).await;
    }
    let gid = Uuid::now_v7();
    store
        .create_group(grp(gid, owner, None, "Team"))
        .await
        .unwrap();
    store.add_members(gid, &[a, b, a]).await.unwrap();
    assert_eq!(store.member_count(gid).await.unwrap(), 2);
    assert_eq!(store.list_member_ids(gid).await.unwrap(), vec![a, b]);
    store
        .remove_members(gid, &[a, Uuid::now_v7()])
        .await
        .unwrap();
    assert_eq!(store.member_count(gid).await.unwrap(), 1);
    assert!(store.add_members(Uuid::now_v7(), &[a]).await.is_err());
    assert!(store.remove_members(Uuid::now_v7(), &[a]).await.is_err());
}

#[tokio::test]
async fn pg_access_grants_replace_list_delete() {
    let pool = PgPool::connect(&crate::require_db!()).await.unwrap();
    let store = PgAccessGrantStore::new(pool);
    let owner = Uuid::now_v7().to_string();
    let group_id = Uuid::now_v7().to_string();
    let resource = Uuid::now_v7();
    assert!(store
        .list_grants("note", resource)
        .await
        .unwrap()
        .is_empty());
    let saved = store
        .replace_grants(
            "note",
            resource,
            vec![
                grant("user", &owner, "read"),
                grant("group", &group_id, "write"),
                grant("user", &owner, "read"),
                grant("anyone", "*", "read"),
                grant("anyone", "x", "read"),
            ],
        )
        .await
        .unwrap();
    assert_eq!(saved.len(), 3);
    assert_eq!(store.list_grants("note", resource).await.unwrap().len(), 3);
    let replaced = store
        .replace_grants("note", resource, vec![grant("group", &group_id, "write")])
        .await
        .unwrap();
    assert_eq!(replaced.len(), 1);
    let listed = store.list_grants("note", resource).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].permission, "write");
    assert_eq!(
        store
            .delete_grants_for_principal("group", &group_id)
            .await
            .unwrap(),
        1
    );
    assert!(store
        .list_grants("note", resource)
        .await
        .unwrap()
        .is_empty());
}
