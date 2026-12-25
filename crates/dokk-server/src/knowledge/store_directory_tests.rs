#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::unwrap_used,
    clippy::assert_is_empty
)]
use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use crate::infra::{MockAccessGrantStore, MockKnowledgeStore};
use crate::store::knowledge::{
    KnowledgeDirectoryRecord, KnowledgeFileLink, KnowledgeRecord, KnowledgeStore,
};

fn kb(user: Uuid, name: &str, updated: i64) -> KnowledgeRecord {
    KnowledgeRecord {
        id: Uuid::now_v7(),
        user_id: user,
        name: name.into(),
        description: format!("{name} description"),
        meta: None,
        created_at: chrono::TimeZone::timestamp_opt(&Utc, updated, 0)
            .single()
            .unwrap(),
        updated_at: chrono::TimeZone::timestamp_opt(&Utc, updated, 0)
            .single()
            .unwrap(),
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

#[tokio::test]
async fn mock_knowledge_directories_tree_and_delete() {
    let grants = Arc::new(MockAccessGrantStore::default());
    let store = MockKnowledgeStore::new(grants);
    let user = Uuid::now_v7();
    let record = kb(user, "kb", 100);
    let id = record.id;
    store.create_knowledge(record).await.unwrap();
    let root = dir(id, "docs", None, user);
    let root_id = root.id;
    assert!(store.create_directory(root).await.unwrap().is_some());
    assert!(store
        .create_directory(dir(id, "docs", None, user))
        .await
        .unwrap()
        .is_none());
    let child = dir(id, "sub", Some(root_id), user);
    let child_id = child.id;
    store.create_directory(child).await.unwrap();
    let grandchild = dir(id, "deep", Some(child_id), user);
    let grandchild_id = grandchild.id;
    store.create_directory(grandchild).await.unwrap();
    assert_eq!(store.list_directories(id).await.unwrap().len(), 3);

    // Cycle rejection and rename conflict.
    assert!(store
        .update_directory(root_id, None, Some(Some(grandchild_id)))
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
        .update_directory(child_id, Some("sub2"), Some(None))
        .await
        .unwrap()
        .is_some());
    let conflict = store
        .update_directory(child_id, Some("docs"), Some(None))
        .await
        .unwrap();
    assert!(conflict.is_none());

    // Deleting with move_files=true reparents files to the deleted dir's parent.
    let file = Uuid::now_v7();
    store
        .add_file_link(link(id, file, user, Some(grandchild_id)))
        .await
        .unwrap();
    let outcome = store.delete_directory(id, child_id, true).await.unwrap();
    assert!(outcome.deleted);
    assert!(outcome.file_ids.is_empty());
    assert!(store
        .get_file_link(id, file)
        .await
        .unwrap()
        .unwrap()
        .directory_id
        .is_none());
    assert!(store.get_directory(grandchild_id).await.unwrap().is_none());

    // move_files=false unlinks files and returns their ids.
    let file2 = Uuid::now_v7();
    store
        .add_file_link(link(id, file2, user, Some(root_id)))
        .await
        .unwrap();
    let outcome = store.delete_directory(id, root_id, false).await.unwrap();
    assert_eq!(outcome.file_ids, vec![file2]);
    assert!(store.get_file_link(id, file2).await.unwrap().is_none());

    let extra = dir(id, "extra", None, user);
    store.create_directory(extra).await.unwrap();
    store.delete_all_directories(id).await.unwrap();
    assert!(store.list_directories(id).await.unwrap().is_empty());
}
