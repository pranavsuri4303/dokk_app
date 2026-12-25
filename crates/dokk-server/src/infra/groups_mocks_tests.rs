#![allow(missing_docs, clippy::assert_is_empty, clippy::too_many_lines)]
use chrono::Utc;
use uuid::Uuid;

use crate::infra::groups_mocks::{MockAccessGrantStore, MockGroupStore};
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

fn update(name: &str) -> GroupUpdate {
    GroupUpdate {
        name: name.into(),
        description: String::new(),
        parent_group_id: None,
        permissions: None,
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
async fn mock_group_crud_and_hierarchy() {
    let store = MockGroupStore::default();
    let (owner, member) = (Uuid::now_v7(), Uuid::now_v7());
    let (root, mid, leaf) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    assert!(store.get_group(root).await.unwrap().is_none());
    assert!(!store.delete_group(root).await.unwrap());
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
    store.add_members(leaf, &[member]).await.unwrap();
    store.add_members(leaf, &[member]).await.unwrap();
    assert_eq!(store.member_count(leaf).await.unwrap(), 1);
    assert_eq!(store.member_count(root).await.unwrap(), 0);
    assert_eq!(store.list_groups(Some(member)).await.unwrap().len(), 3);
    assert_eq!(store.list_groups(Some(owner)).await.unwrap().len(), 0);
    assert_eq!(store.list_groups(None).await.unwrap().len(), 3);
    assert!(store.user_is_member(root, member).await.unwrap());
    assert!(!store.user_is_member(leaf, owner).await.unwrap());
    assert_eq!(
        store.ancestor_ids(leaf).await.unwrap(),
        vec![leaf, mid, root]
    );
    assert!(store.ancestor_ids(Uuid::now_v7()).await.unwrap().is_empty());

    let updated = store
        .update_group(
            mid,
            GroupUpdate {
                name: "Middle".into(),
                description: "d".into(),
                parent_group_id: None,
                permissions: Some(serde_json::json!({"k": true})),
            },
        )
        .await
        .unwrap();
    assert_eq!(updated.name, "Middle");
    assert_eq!(updated.permissions.unwrap()["k"], true);
    assert!(store
        .update_group(Uuid::now_v7(), update("x"))
        .await
        .is_err());

    store.remove_members(mid, &[member]).await.unwrap();
    store.remove_members(leaf, &[member]).await.unwrap();
    assert_eq!(store.member_count(leaf).await.unwrap(), 0);
    assert!(store.add_members(Uuid::now_v7(), &[member]).await.is_err());
    assert!(store
        .remove_members(Uuid::now_v7(), &[member])
        .await
        .is_err());
    assert!(store.delete_group(mid).await.unwrap());
    assert_eq!(
        store
            .get_group(leaf)
            .await
            .unwrap()
            .unwrap()
            .parent_group_id,
        Some(root)
    );
}

#[tokio::test]
async fn mock_grants_normalize_replace_and_delete() {
    let store = MockAccessGrantStore::default();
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
                grant("anyone", "*", "read"),
                grant("anyone", "*", "write"),
                grant("anyone", "x", "read"),
                grant("group", "", "read"),
                grant("team", "t1", "read"),
                grant("group", &group_id, "admin"),
                grant("user", &owner, "read"),
                grant("user", &owner, "read"),
                grant("group", &group_id, "write"),
            ],
        )
        .await
        .unwrap();
    assert_eq!(saved.len(), 3);
    assert_eq!(store.list_grants("note", resource).await.unwrap().len(), 3);
    let replaced = store
        .replace_grants("note", resource, vec![grant("group", &group_id, "read")])
        .await
        .unwrap();
    assert_eq!(replaced.len(), 1);
    assert_eq!(store.list_grants("note", resource).await.unwrap().len(), 1);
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
