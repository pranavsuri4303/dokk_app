#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::unwrap_used,
    clippy::assert_is_empty,
    clippy::too_many_lines
)]
use std::sync::Arc;

use chrono::{TimeZone, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::infra::{MockAccessGrantStore, MockKnowledgeChunkStore, MockKnowledgeStore};
use crate::store::access_grants::{AccessGrantInput, AccessGrantStore};
use crate::store::knowledge::{
    grant_matches, has_read_access, has_write_access, KnowledgeDirectoryRecord, KnowledgeFileLink,
    KnowledgeFilter, KnowledgeListQuery, KnowledgePermission, KnowledgeRecord, KnowledgeScope,
    KnowledgeStore,
};
use crate::store::knowledge_chunks::{ChunkSearch, KnowledgeChunkStore, NewChunk, EMBEDDING_DIM};

fn ts(secs: i64) -> chrono::DateTime<Utc> {
    Utc.timestamp_opt(secs, 0).single().unwrap()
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

fn grant(principal_type: &str, principal_id: &str, permission: &str) -> AccessGrantInput {
    AccessGrantInput {
        principal_type: principal_type.to_string(),
        principal_id: principal_id.to_string(),
        permission: permission.to_string(),
    }
}

fn link(kb_id: Uuid, file_id: Uuid, user: Uuid, dir: Option<Uuid>) -> KnowledgeFileLink {
    KnowledgeFileLink {
        id: Uuid::now_v7(),
        knowledge_id: kb_id,
        file_id,
        directory_id: dir,
        user_id: user,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }
}

fn dir(kb_id: Uuid, name: &str, parent: Option<Uuid>, user: Uuid) -> KnowledgeDirectoryRecord {
    KnowledgeDirectoryRecord {
        id: Uuid::now_v7(),
        knowledge_id: kb_id,
        parent_id: parent,
        name: name.to_string(),
        user_id: user,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }
}

fn vector(seed: &str) -> Vec<f32> {
    crate::knowledge::embedder::embed_text(seed)
}

#[tokio::test]
async fn mock_knowledge_crud_and_missing_returns_none() {
    let grants = Arc::new(MockAccessGrantStore::default());
    let store = MockKnowledgeStore::new(grants);
    let user = Uuid::now_v7();
    let record = kb(user, "alpha", 100);
    let id = record.id;
    let created = store.create_knowledge(record).await.unwrap();
    assert_eq!(created.id, id);
    assert_eq!(
        store.get_knowledge(id).await.unwrap().unwrap().name,
        "alpha"
    );

    let updated = store
        .update_knowledge(id, "beta", "new desc", Some(json!({"max_file_count": 5})))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated.name, "beta");
    assert_eq!(updated.description, "new desc");
    assert_eq!(updated.meta.unwrap()["max_file_count"], 5);

    store.touch_knowledge(id).await.unwrap();
    assert!(store.delete_knowledge(id).await.unwrap());
    assert!(store.get_knowledge(id).await.unwrap().is_none());
    assert!(!store.delete_knowledge(id).await.unwrap());
    assert!(store
        .update_knowledge(Uuid::now_v7(), "x", "y", None)
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn mock_knowledge_visibility_and_access_helpers() {
    let grants = Arc::new(MockAccessGrantStore::default());
    let store = MockKnowledgeStore::new(grants.clone());
    let owner = Uuid::now_v7();
    let other = Uuid::now_v7();
    let record = kb(owner, "owned", 10);
    let id = record.id;
    store.create_knowledge(record).await.unwrap();
    let record = store.get_knowledge(id).await.unwrap().unwrap();
    let rows = grants.list_grants("knowledge", id).await.unwrap();
    assert!(has_read_access(&record, &rows, &scope(owner)));
    assert!(has_write_access(&record, &rows, &scope(owner)));
    assert!(!has_read_access(&record, &rows, &scope(other)));

    // Admin bypass sees everything.
    let admin_scope = KnowledgeScope {
        user_id: other,
        group_ids: Vec::new(),
        bypass: true,
    };
    assert!(has_read_access(&record, &rows, &admin_scope));
    assert!(has_write_access(&record, &rows, &admin_scope));

    grants
        .replace_grants(
            "knowledge",
            id,
            vec![grant("user", &other.to_string(), "read")],
        )
        .await
        .unwrap();
    let rows = grants.list_grants("knowledge", id).await.unwrap();
    assert!(has_read_access(&record, &rows, &scope(other)));
    assert!(!has_write_access(&record, &rows, &scope(other)));

    let mut group_scope = scope(other);
    let group = Uuid::now_v7();
    group_scope.group_ids.push(group);
    grants
        .replace_grants(
            "knowledge",
            id,
            vec![grant("group", &group.to_string(), "write")],
        )
        .await
        .unwrap();
    let rows = grants.list_grants("knowledge", id).await.unwrap();
    assert!(has_write_access(&record, &rows, &group_scope));
    assert!(!grant_matches(&rows[0], &scope(other), "write"));
    // Public read: both user '*' and anyone '*' wildcards count.
    grants
        .replace_grants("knowledge", id, vec![grant("anyone", "*", "read")])
        .await
        .unwrap();
    let rows = grants.list_grants("knowledge", id).await.unwrap();
    assert!(has_read_access(&record, &rows, &scope(Uuid::now_v7())));
}

#[tokio::test]
async fn mock_knowledge_search_filters_and_ordering() {
    let grants = Arc::new(MockAccessGrantStore::default());
    let store = MockKnowledgeStore::new(grants.clone());
    let owner = Uuid::now_v7();
    let mut a = kb(owner, "alpha", 10);
    a.meta = Some(json!({"source": "external"}));
    let b = kb(owner, "beta", 20);
    let c = kb(Uuid::now_v7(), "gamma", 30);
    let (a_id, b_id, c_id) = (a.id, b.id, c.id);
    for k in [a, b, c] {
        store.create_knowledge(k).await.unwrap();
    }
    grants
        .replace_grants(
            "knowledge",
            c_id,
            vec![grant("user", &owner.to_string(), "read")],
        )
        .await
        .unwrap();

    let owner_scope = scope(owner);
    let list = |filter: KnowledgeFilter| KnowledgeListQuery {
        scope: owner_scope.clone(),
        filter,
        skip: 0,
        limit: 30,
    };
    let (items, total) = store
        .search_knowledge(list(KnowledgeFilter::default()))
        .await
        .unwrap();
    assert_eq!(total, 3);
    assert_eq!(items[0].knowledge.id, c_id); // updated_at desc
    assert_eq!(items[2].knowledge.id, a_id);

    let (items, _) = store
        .search_knowledge(list(KnowledgeFilter {
            source: Some("local".into()),
            ..KnowledgeFilter::default()
        }))
        .await
        .unwrap();
    assert_eq!(items.len(), 2);
    let (items, _) = store
        .search_knowledge(list(KnowledgeFilter {
            source: Some("external".into()),
            ..KnowledgeFilter::default()
        }))
        .await
        .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].knowledge.id, a_id);

    let (items, _) = store
        .search_knowledge(list(KnowledgeFilter {
            view_option: Some("created".into()),
            ..KnowledgeFilter::default()
        }))
        .await
        .unwrap();
    assert!(items.iter().all(|i| i.knowledge.user_id == owner));

    let (items, _) = store
        .search_knowledge(list(KnowledgeFilter {
            view_option: Some("shared".into()),
            ..KnowledgeFilter::default()
        }))
        .await
        .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].knowledge.id, c_id);

    let (items, _) = store
        .search_knowledge(list(KnowledgeFilter {
            query: Some("GAM".into()),
            ..KnowledgeFilter::default()
        }))
        .await
        .unwrap();
    assert_eq!(items.len(), 1);

    let (items, _) = store
        .search_knowledge(list(KnowledgeFilter {
            owner_ids: vec![owner],
            order_by: Some("name".into()),
            direction: Some("asc".into()),
            ..KnowledgeFilter::default()
        }))
        .await
        .unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].knowledge.id, a_id);

    // permission=read_only returns the shared KB only for non-admin callers.
    grants
        .replace_grants(
            "knowledge",
            c_id,
            vec![grant("user", &owner.to_string(), "read")],
        )
        .await
        .unwrap();
    let (items, _) = store
        .search_knowledge(list(KnowledgeFilter {
            permission: Some(KnowledgePermission::ReadOnly),
            ..KnowledgeFilter::default()
        }))
        .await
        .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].knowledge.id, c_id);

    let (items, _) = store
        .search_knowledge(list(KnowledgeFilter {
            permission: Some(KnowledgePermission::Write),
            ..KnowledgeFilter::default()
        }))
        .await
        .unwrap();
    assert_eq!(items.len(), 2);
    assert!(items.iter().any(|i| i.knowledge.id == b_id));
}

#[tokio::test]
async fn mock_knowledge_links_and_owners() {
    let grants = Arc::new(MockAccessGrantStore::default());
    let store = MockKnowledgeStore::new(grants);
    let user = Uuid::now_v7();
    let record = kb(user, "kb", 100);
    let id = record.id;
    store.create_knowledge(record).await.unwrap();
    let file = Uuid::now_v7();

    let first = store
        .add_file_link(link(id, file, user, None))
        .await
        .unwrap();
    assert!(first.is_some());
    assert!(store
        .add_file_link(link(id, file, user, None))
        .await
        .unwrap()
        .is_none());
    assert!(store.get_file_link(id, file).await.unwrap().is_some());
    assert_eq!(store.count_files(id).await.unwrap(), 1);

    let directory = dir(id, "folder", None, user);
    let dir_id = directory.id;
    store.create_directory(directory).await.unwrap();
    assert!(store
        .set_file_directory(id, file, Some(dir_id))
        .await
        .unwrap());
    let link = store.get_file_link(id, file).await.unwrap().unwrap();
    assert_eq!(link.directory_id, Some(dir_id));
    assert!(!store
        .set_file_directory(id, Uuid::now_v7(), None)
        .await
        .unwrap());

    assert_eq!(store.list_file_links_for(&[id]).await.unwrap().len(), 1);
    assert!(store.list_file_links_for(&[]).await.unwrap().is_empty());
    assert_eq!(
        store.list_owner_ids(&scope(user)).await.unwrap(),
        vec![user]
    );
    assert!(store.remove_file_link(id, file).await.unwrap());
    assert!(!store.remove_file_link(id, file).await.unwrap());
    assert_eq!(store.count_files(id).await.unwrap(), 0);
}

#[tokio::test]
async fn mock_chunks_replace_search_and_delete() {
    let store = MockKnowledgeChunkStore::default();
    let kb_a = Uuid::now_v7();
    let kb_b = Uuid::now_v7();
    let file = Uuid::now_v7();
    let chunk = |kb_id: Uuid, idx: i32, text: &str| NewChunk {
        file_id: file,
        knowledge_id: kb_id,
        chunk_index: idx,
        content: text.to_string(),
        embedding: vector(text),
    };
    assert_eq!(
        store
            .replace_file_chunks(
                kb_a,
                file,
                vec![chunk(kb_a, 0, "alpha beta"), chunk(kb_a, 1, "gamma")]
            )
            .await
            .unwrap(),
        2
    );
    assert_eq!(store.stored(kb_a, file).len(), 2);
    assert_eq!(
        store
            .replace_file_chunks(kb_a, file, vec![chunk(kb_a, 0, "delta")])
            .await
            .unwrap(),
        1
    );
    assert_eq!(store.stored(kb_a, file).len(), 1);
    assert!(store
        .replace_file_chunks(
            kb_a,
            file,
            vec![NewChunk {
                file_id: file,
                knowledge_id: kb_a,
                chunk_index: 0,
                content: "bad".into(),
                embedding: vec![0.0; 3],
            }]
        )
        .await
        .is_err());

    store
        .replace_file_chunks(kb_b, file, vec![chunk(kb_b, 0, "beta beta")])
        .await
        .unwrap();
    let hits = store
        .search_chunks(&ChunkSearch {
            knowledge_ids: vec![kb_a, kb_b],
            embedding: vector("beta"),
            limit: 5,
        })
        .await
        .unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].knowledge_id, kb_b);
    assert!(hits[0].score > hits[1].score);
    assert_eq!(
        store
            .search_chunks(&ChunkSearch {
                knowledge_ids: vec![kb_a],
                embedding: vector("beta"),
                limit: 0,
            })
            .await
            .unwrap()
            .len(),
        0
    );
    assert!(store
        .search_chunks(&ChunkSearch {
            knowledge_ids: vec![kb_a],
            embedding: vec![0.0; EMBEDDING_DIM - 1],
            limit: 1,
        })
        .await
        .is_err());
    assert_eq!(store.count_chunks(kb_a).await.unwrap(), 1);
    assert_eq!(store.delete_file_chunks(kb_a, file).await.unwrap(), 1);
    assert_eq!(store.count_chunks(kb_a).await.unwrap(), 0);
    assert_eq!(store.delete_knowledge_chunks(kb_b).await.unwrap(), 1);
}
