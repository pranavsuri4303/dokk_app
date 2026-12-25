#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::unwrap_used,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]
use chrono::Utc;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::infra::{
    insert_test_user, migrated_test_pool, PgAccessGrantStore, PgFileStore, PgKnowledgeStore,
};
use crate::store::access_grants::{AccessGrantInput, AccessGrantStore};
use crate::store::knowledge::{
    KnowledgeFilter, KnowledgeListQuery, KnowledgePermission, KnowledgeRecord, KnowledgeScope,
    KnowledgeStore,
};
use crate::store::{ContentStatus, FileRecord, FileStore};

async fn setup() -> Option<PgPool> {
    let url = crate::infra::database_url_for_tests()?;
    Some(migrated_test_pool(&url).await)
}

fn ts(secs: i64) -> chrono::DateTime<Utc> {
    chrono::TimeZone::timestamp_opt(&Utc, secs, 0)
        .single()
        .unwrap()
}

fn kb(user: Uuid, name: &str, updated: i64) -> KnowledgeRecord {
    KnowledgeRecord {
        id: Uuid::now_v7(),
        user_id: user,
        name: name.to_string(),
        description: format!("{name} description"),
        meta: None,
        created_at: ts(updated),
        updated_at: ts(updated),
    }
}

fn scope(user: Uuid) -> KnowledgeScope {
    KnowledgeScope {
        user_id: user,
        group_ids: Vec::new(),
        bypass: false,
    }
}

fn grant(principal: &str, id: &str, permission: &str) -> AccessGrantInput {
    AccessGrantInput {
        principal_type: principal.to_string(),
        principal_id: id.to_string(),
        permission: permission.to_string(),
    }
}

async fn file(pool: &PgPool, user: Uuid, name: &str) -> FileRecord {
    let now = Utc::now();
    PgFileStore::new(pool.clone())
        .create_file(FileRecord {
            id: Uuid::now_v7(),
            user_id: user,
            hash: None,
            filename: name.into(),
            path: None,
            content_status: ContentStatus::Ready,
            meta: Some(json!({"name": name})),
            created_at: now,
            updated_at: now,
        })
        .await
        .unwrap()
}

#[tokio::test]
async fn pg_knowledge_crud_search_and_visibility() {
    let Some(pool) = setup().await else { return };
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    insert_test_user(&pool, owner).await;
    insert_test_user(&pool, other).await;
    let store = PgKnowledgeStore::new(pool.clone());
    let grants = PgAccessGrantStore::new(pool.clone());
    let tag = Uuid::now_v7().simple().to_string();

    let mut k1 = kb(owner, &format!("gamma {tag}"), 1000);
    let mut k2 = kb(owner, &format!("alpha {tag}"), 2000);
    k2.meta = Some(json!({"source": "external"}));
    let k3 = kb(other, &format!("beta {tag}"), 3000);
    let (k1_id, k2_id, k3_id) = (k1.id, k2.id, k3.id);
    k1 = store.create_knowledge(k1).await.unwrap();
    store.create_knowledge(k2).await.unwrap();
    store.create_knowledge(k3).await.unwrap();

    let got = store.get_knowledge(k1_id).await.unwrap().unwrap();
    assert_eq!(got.name, k1.name);
    let updated = store
        .update_knowledge(
            k1_id,
            "renamed",
            "new desc",
            Some(json!({"max_file_count": 3})),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated.name, "renamed");
    assert_eq!(updated.meta.unwrap()["max_file_count"], 3);
    store.touch_knowledge(k1_id).await.unwrap();
    assert!(store
        .update_knowledge(Uuid::now_v7(), "x", "y", None)
        .await
        .unwrap()
        .is_none());

    let owner_scope = scope(owner);
    let list = |filter: KnowledgeFilter| KnowledgeListQuery {
        scope: owner_scope.clone(),
        filter,
        skip: 0,
        limit: 30,
    };
    let (items, total) = store
        .search_knowledge(list(KnowledgeFilter {
            owner_ids: vec![owner],
            ..KnowledgeFilter::default()
        }))
        .await
        .unwrap();
    assert_eq!(total, 2);
    assert_eq!(items.len(), 2);
    let names: Vec<_> = items.iter().map(|i| i.knowledge.name.clone()).collect();
    assert!(names.iter().any(|n| n.starts_with("renamed")));
    assert!(names.iter().any(|n| n.starts_with("alpha")));

    let (items, _) = store
        .search_knowledge(list(KnowledgeFilter {
            owner_ids: vec![owner],
            source: Some("external".into()),
            ..KnowledgeFilter::default()
        }))
        .await
        .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].knowledge.id, k2_id);

    let (items, _) = store
        .search_knowledge(list(KnowledgeFilter {
            owner_ids: vec![owner],
            query: Some("renamed".into()),
            order_by: Some("name".into()),
            direction: Some("asc".into()),
            ..KnowledgeFilter::default()
        }))
        .await
        .unwrap();
    assert_eq!(items.len(), 1);

    // No grant yet: k3 is not visible to `owner`; owner's own KBs are not visible to `other`.
    let (items, _) = store
        .search_knowledge(list(KnowledgeFilter {
            owner_ids: vec![other],
            ..KnowledgeFilter::default()
        }))
        .await
        .unwrap();
    assert!(items.is_empty());
    let (_, other_total) = store
        .search_knowledge(KnowledgeListQuery {
            scope: scope(other),
            filter: KnowledgeFilter::default(),
            skip: 0,
            limit: 30,
        })
        .await
        .unwrap();
    assert_eq!(other_total, 1);

    // Grant read on k3: owner sees it under view_option=shared and read_only.
    grants
        .replace_grants(
            "knowledge",
            k3_id,
            vec![grant("user", &owner.to_string(), "read")],
        )
        .await
        .unwrap();
    let (items, _) = store
        .search_knowledge(KnowledgeListQuery {
            scope: owner_scope.clone(),
            filter: KnowledgeFilter {
                owner_ids: vec![other],
                ..KnowledgeFilter::default()
            },
            skip: 0,
            limit: 30,
        })
        .await
        .unwrap();
    assert_eq!(items.len(), 1);
    let (items, _) = store
        .search_knowledge(KnowledgeListQuery {
            scope: owner_scope.clone(),
            filter: KnowledgeFilter {
                view_option: Some("shared".into()),
                permission: Some(KnowledgePermission::ReadOnly),
                ..KnowledgeFilter::default()
            },
            skip: 0,
            limit: 30,
        })
        .await
        .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].knowledge.id, k3_id);
    let (items, _) = store
        .search_knowledge(KnowledgeListQuery {
            scope: owner_scope.clone(),
            filter: KnowledgeFilter {
                permission: Some(KnowledgePermission::Write),
                owner_ids: vec![owner, other],
                ..KnowledgeFilter::default()
            },
            skip: 0,
            limit: 30,
        })
        .await
        .unwrap();
    assert_eq!(items.len(), 2);

    // Admin bypass sees every KB.
    let (_, all_total) = store
        .search_knowledge(KnowledgeListQuery {
            scope: KnowledgeScope {
                user_id: owner,
                group_ids: Vec::new(),
                bypass: true,
            },
            filter: KnowledgeFilter::default(),
            skip: 0,
            limit: 30,
        })
        .await
        .unwrap();
    assert!(all_total >= 3);

    let owners = store.list_owner_ids(&owner_scope).await.unwrap();
    assert!(owners.contains(&owner));
    assert!(owners.contains(&other));
    let other_owners = store.list_owner_ids(&scope(other)).await.unwrap();
    assert_eq!(other_owners, vec![other]);

    assert!(store.delete_knowledge(k1_id).await.unwrap());
    assert!(store.get_knowledge(k1_id).await.unwrap().is_none());
    assert!(!store.delete_knowledge(k1_id).await.unwrap());
    let _ = tag;
}

#[tokio::test]
async fn pg_knowledge_links_and_directories() {
    let Some(pool) = setup().await else { return };
    let owner = Uuid::now_v7();
    insert_test_user(&pool, owner).await;
    let store = PgKnowledgeStore::new(pool.clone());
    let k = store
        .create_knowledge(kb(owner, "tree", 100))
        .await
        .unwrap();
    let f = file(&pool, owner, "doc.txt").await;

    let now = Utc::now();
    let root = crate::store::knowledge::KnowledgeDirectoryRecord {
        id: Uuid::now_v7(),
        knowledge_id: k.id,
        parent_id: None,
        name: "docs".into(),
        user_id: owner,
        created_at: now,
        updated_at: now,
    };
    let root_id = root.id;
    assert!(store.create_directory(root).await.unwrap().is_some());
    let dup = crate::store::knowledge::KnowledgeDirectoryRecord {
        id: Uuid::now_v7(),
        knowledge_id: k.id,
        parent_id: None,
        name: "docs".into(),
        user_id: owner,
        created_at: now,
        updated_at: now,
    };
    assert!(store.create_directory(dup).await.unwrap().is_none());
    let child = crate::store::knowledge::KnowledgeDirectoryRecord {
        id: Uuid::now_v7(),
        knowledge_id: k.id,
        parent_id: Some(root_id),
        name: "sub".into(),
        user_id: owner,
        created_at: now,
        updated_at: now,
    };
    let child_id = child.id;
    store.create_directory(child).await.unwrap();
    assert_eq!(store.list_directories(k.id).await.unwrap().len(), 2);

    // Cycle and rename conflicts are rejected; a valid rename works.
    assert!(store
        .update_directory(root_id, None, Some(Some(child_id)))
        .await
        .unwrap()
        .is_none());
    let renamed = store
        .update_directory(child_id, Some("sub2"), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(renamed.name, "sub2");
    assert!(store
        .update_directory(child_id, Some("docs"), Some(None))
        .await
        .unwrap()
        .is_none());

    let link = crate::store::knowledge::KnowledgeFileLink {
        id: Uuid::now_v7(),
        knowledge_id: k.id,
        file_id: f.id,
        directory_id: Some(child_id),
        user_id: owner,
        created_at: now,
        updated_at: now,
    };
    assert!(store.add_file_link(link).await.unwrap().is_some());
    let dup_link = crate::store::knowledge::KnowledgeFileLink {
        id: Uuid::now_v7(),
        knowledge_id: k.id,
        file_id: f.id,
        directory_id: None,
        user_id: owner,
        created_at: now,
        updated_at: now,
    };
    assert!(store.add_file_link(dup_link).await.unwrap().is_none());
    assert_eq!(store.count_files(k.id).await.unwrap(), 1);
    assert_eq!(store.list_file_links_for(&[k.id]).await.unwrap().len(), 1);
    assert!(store.list_file_links_for(&[]).await.unwrap().is_empty());
    assert!(store
        .set_file_directory(k.id, f.id, Some(root_id))
        .await
        .unwrap());
    assert!(!store
        .set_file_directory(k.id, Uuid::now_v7(), None)
        .await
        .unwrap());

    // Delete child subtree with move_files=true keeps the link (reparented to root).
    let outcome = store.delete_directory(k.id, child_id, true).await.unwrap();
    assert!(outcome.deleted);
    assert!(outcome.file_ids.is_empty());
    assert!(store.get_directory(child_id).await.unwrap().is_none());
    assert_eq!(
        store
            .get_file_link(k.id, f.id)
            .await
            .unwrap()
            .unwrap()
            .directory_id,
        Some(root_id)
    );

    // Delete root with move_files=false unlinks the file and returns its id.
    let outcome = store.delete_directory(k.id, root_id, false).await.unwrap();
    assert_eq!(outcome.file_ids, vec![f.id]);
    assert!(store.get_file_link(k.id, f.id).await.unwrap().is_none());
    assert_eq!(store.remove_all_file_links(k.id).await.unwrap(), 0);

    let extra = crate::store::knowledge::KnowledgeDirectoryRecord {
        id: Uuid::now_v7(),
        knowledge_id: k.id,
        parent_id: None,
        name: "extra".into(),
        user_id: owner,
        created_at: now,
        updated_at: now,
    };
    store.create_directory(extra).await.unwrap();
    assert_eq!(store.delete_all_directories(k.id).await.unwrap(), 1);
    assert!(store.list_directories(k.id).await.unwrap().is_empty());
    assert!(!store.remove_file_link(k.id, f.id).await.unwrap());
    assert!(store.delete_knowledge(k.id).await.unwrap());
}
