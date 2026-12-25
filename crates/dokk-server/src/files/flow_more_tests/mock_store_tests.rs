//! Mock-file-store unit tests (moved out of `infra/files_mocks.rs` for the
//! file-length ratchet).
#![allow(clippy::missing_panics_doc, clippy::assert_is_empty)]
use chrono::{DateTime, TimeZone, Utc};
use uuid::Uuid;

use crate::error::ServerError;
use crate::infra::MockFileStore;
use crate::store::{ContentStatus, FileRecord, FileStore};

fn ts(secs: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(secs, 0).single().unwrap()
}

fn rec(user: Uuid, name: &str, hash: Option<&str>, updated: i64) -> FileRecord {
    let t = ts(updated);
    FileRecord {
        id: Uuid::now_v7(),
        user_id: user,
        hash: hash.map(str::to_string),
        filename: name.to_string(),
        path: None,
        content_status: ContentStatus::Pending,
        meta: Some(serde_json::json!({"name": name})),
        created_at: t,
        updated_at: t,
    }
}

#[tokio::test]
async fn mock_file_crud_roundtrip() {
    let store = MockFileStore::default();
    let uid = Uuid::now_v7();
    let record = rec(uid, "a.txt", Some("h1"), 100);
    let id = record.id;
    let created = store.create_file(record).await.unwrap();
    assert_eq!(created.id, id);
    assert_eq!(store.get_file(id).await.unwrap().unwrap().filename, "a.txt");
    let renamed = store.rename_file(id, "b.txt").await.unwrap().unwrap();
    assert_eq!(renamed.filename, "b.txt");
    assert_eq!(renamed.meta.unwrap()["name"], "b.txt");
    assert!(store.delete_file(id).await.unwrap());
    assert!(store.get_file(id).await.unwrap().is_none());
    assert!(!store.delete_file(id).await.unwrap());
}

#[tokio::test]
async fn mock_file_missing_returns_none() {
    let store = MockFileStore::default();
    let id = Uuid::now_v7();
    assert!(store.get_file(id).await.unwrap().is_none());
    assert!(store.rename_file(id, "x").await.unwrap().is_none());
    assert!(store
        .update_content_status(id, ContentStatus::Processing, None)
        .await
        .unwrap()
        .is_none());
    assert!(store
        .find_file_by_hash(Uuid::now_v7(), "nope")
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn mock_file_hash_dedup_scoped_to_user() {
    let store = MockFileStore::default();
    let (u1, u2) = (Uuid::now_v7(), Uuid::now_v7());
    let a = rec(u1, "a.txt", Some("same"), 100);
    let a_id = a.id;
    store.create_file(a).await.unwrap();
    store
        .create_file(rec(u1, "b.txt", Some("same"), 200))
        .await
        .unwrap();
    store
        .create_file(rec(u2, "other.txt", Some("same"), 300))
        .await
        .unwrap();
    // Latest row of the same user wins; another user's row is never matched.
    let hit = store.find_file_by_hash(u1, "same").await.unwrap().unwrap();
    assert_eq!(hit.filename, "b.txt");
    assert!(hit.id != a_id);
    assert_eq!(
        store
            .find_file_by_hash(u2, "same")
            .await
            .unwrap()
            .unwrap()
            .filename,
        "other.txt"
    );
    assert!(store
        .find_file_by_hash(u1, "absent")
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn mock_file_list_order_pagination_and_count() {
    let store = MockFileStore::default();
    let (u1, u2) = (Uuid::now_v7(), Uuid::now_v7());
    for i in 1..=3 {
        store
            .create_file(rec(u1, &format!("f{i}.txt"), None, i))
            .await
            .unwrap();
    }
    store
        .create_file(rec(u2, "other.txt", None, 9))
        .await
        .unwrap();
    let listed = store.list_files(Some(u1), 0, 50).await.unwrap();
    assert_eq!(listed.len(), 3);
    assert_eq!(listed[0].filename, "f3.txt");
    assert_eq!(listed[2].filename, "f1.txt");
    let paged = store.list_files(Some(u1), 1, 1).await.unwrap();
    assert_eq!(paged.len(), 1);
    assert_eq!(paged[0].filename, "f2.txt");
    assert_eq!(store.count_files(Some(u1)).await.unwrap(), 3);
    assert_eq!(store.count_files(None).await.unwrap(), 4);
    assert_eq!(store.list_files(None, 0, 50).await.unwrap().len(), 4);
}

#[tokio::test]
async fn mock_file_search_glob_case_insensitive() {
    let store = MockFileStore::default();
    let (u1, u2) = (Uuid::now_v7(), Uuid::now_v7());
    store
        .create_file(rec(u1, "Notes.TXT", None, 1))
        .await
        .unwrap();
    store
        .create_file(rec(u1, "report.pdf", None, 2))
        .await
        .unwrap();
    store
        .create_file(rec(u2, "secret.txt", None, 3))
        .await
        .unwrap();
    let hits = store.search_files(Some(u1), "*.txt", 0, 100).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].filename, "Notes.TXT");
    assert!(store
        .search_files(Some(u1), "*.md", 0, 100)
        .await
        .unwrap()
        .is_empty());
    let all = store.search_files(None, "*", 0, 100).await.unwrap();
    assert_eq!(all.len(), 3);
    let limited = store.search_files(Some(u1), "*", 0, 1).await.unwrap();
    assert_eq!(limited.len(), 1);
}

#[tokio::test]
async fn mock_file_status_transitions_and_error_meta() {
    let store = MockFileStore::default();
    let record = rec(Uuid::now_v7(), "a.txt", None, 1);
    let id = record.id;
    store.create_file(record).await.unwrap();

    let p = store
        .update_content_status(id, ContentStatus::Processing, None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(p.content_status, ContentStatus::Processing);
    let e = store
        .update_content_status(id, ContentStatus::Error, Some("boom"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(e.content_status, ContentStatus::Error);
    assert_eq!(e.meta.as_ref().unwrap()["error"], "boom");
    // Retry clears the error, then completes.
    let retry = store
        .update_content_status(id, ContentStatus::Processing, None)
        .await
        .unwrap()
        .unwrap();
    assert!(retry.meta.as_ref().unwrap().get("error").is_none());
    let ready = store
        .update_content_status(id, ContentStatus::Ready, None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ready.content_status, ContentStatus::Ready);
    // Ready is terminal.
    let err = store
        .update_content_status(id, ContentStatus::Processing, None)
        .await
        .unwrap_err();
    assert!(matches!(err, ServerError::Conflict(_)));
}

#[tokio::test]
async fn mock_file_pending_cannot_skip_to_ready() {
    let store = MockFileStore::default();
    let record = rec(Uuid::now_v7(), "a.txt", None, 1);
    let id = record.id;
    store.create_file(record).await.unwrap();
    assert!(store
        .update_content_status(id, ContentStatus::Ready, None)
        .await
        .is_err());
    assert_eq!(
        store.snapshot(id).unwrap().content_status,
        ContentStatus::Pending
    );
}

#[tokio::test]
async fn mock_file_blob_and_content_methods() {
    let store = MockFileStore::default();
    let uid = Uuid::now_v7();
    let record = rec(uid, "a.md", None, 1);
    let id = record.id;
    store
        .create_file_with_blob(record, b"# Title")
        .await
        .unwrap();
    assert_eq!(
        store.get_file_blob(id).await.unwrap().as_deref(),
        Some(&b"# Title"[..])
    );
    assert!(store.get_file_blob(Uuid::now_v7()).await.unwrap().is_none());

    let with_content = store
        .set_file_content(id, Some("# Title"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(with_content.meta.as_ref().unwrap()["content"], "# Title");
    assert_eq!(with_content.meta.as_ref().unwrap()["name"], "a.md");
    let cleared = store.set_file_content(id, None).await.unwrap().unwrap();
    assert!(cleared.meta.as_ref().unwrap().get("content").is_none());
    assert!(store
        .set_file_content(Uuid::now_v7(), Some("x"))
        .await
        .unwrap()
        .is_none());

    // A row without bytes has no blob; delete removes both.
    let plain = rec(uid, "b.txt", None, 2);
    let plain_id = plain.id;
    store.create_file(plain).await.unwrap();
    assert!(store.get_file_blob(plain_id).await.unwrap().is_none());
    assert!(store.delete_file(id).await.unwrap());
    assert!(store.get_file_blob(id).await.unwrap().is_none());
    store.delete_all_files().await.unwrap();
    assert!(store.get_file_blob(plain_id).await.unwrap().is_none());
}

#[tokio::test]
async fn mock_file_delete_all() {
    let store = MockFileStore::default();
    store
        .create_file(rec(Uuid::now_v7(), "a.txt", None, 1))
        .await
        .unwrap();
    store
        .create_file(rec(Uuid::now_v7(), "b.txt", None, 2))
        .await
        .unwrap();
    assert!(store.delete_all_files().await.unwrap());
    assert_eq!(store.count_files(None).await.unwrap(), 0);
}
