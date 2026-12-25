//! Postgres file-store tests (moved out of `infra/files_pg.rs` for the
//! file-length ratchet).
#![allow(clippy::assert_is_empty)]
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::infra::{insert_test_user, migrated_test_pool, PgFileStore};
use crate::store::{ContentStatus, FileRecord, FileStore};

async fn setup(url: &str) -> PgPool {
    let pool = migrated_test_pool(url).await;
    // Migration 0004 (integrator-authored) adds `files.blob`; this makes
    // the lane's PG suite forward-compatible until it lands.
    sqlx::query("ALTER TABLE files ADD COLUMN IF NOT EXISTS blob bytea")
        .execute(&pool)
        .await
        .expect("files.blob column");
    pool
}

fn rec(user: Uuid, name: &str, hash: Option<&str>, ts: DateTime<Utc>) -> FileRecord {
    FileRecord {
        id: Uuid::now_v7(),
        user_id: user,
        hash: hash.map(str::to_string),
        filename: name.to_string(),
        path: None,
        content_status: ContentStatus::Pending,
        meta: Some(serde_json::json!({"name": name})),
        created_at: ts,
        updated_at: ts,
    }
}

#[tokio::test]
async fn pg_file_create_get_and_hash_dedup() {
    let url = crate::require_db!();
    let pool = setup(&url).await;
    let uid = Uuid::now_v7();
    insert_test_user(&pool, uid).await;
    let store = PgFileStore::new(pool);

    let now = Utc::now();
    let created = store
        .create_file(rec(uid, "a.txt", Some("h1"), now))
        .await
        .unwrap();
    assert_eq!(created.content_status, ContentStatus::Pending);
    let found = store.get_file(created.id).await.unwrap().unwrap();
    assert_eq!(found.filename, "a.txt");
    assert_eq!(found.hash.as_deref(), Some("h1"));

    let hit = store.find_file_by_hash(uid, "h1").await.unwrap().unwrap();
    assert_eq!(hit.id, created.id);
    // Another user never matches; an unknown hash is None.
    assert!(store
        .find_file_by_hash(Uuid::now_v7(), "h1")
        .await
        .unwrap()
        .is_none());
    assert!(store
        .find_file_by_hash(uid, "nope")
        .await
        .unwrap()
        .is_none());
    assert!(store.get_file(Uuid::now_v7()).await.unwrap().is_none());
}

#[tokio::test]
async fn pg_file_list_search_and_count() {
    let url = crate::require_db!();
    let pool = setup(&url).await;
    let uid = Uuid::now_v7();
    insert_test_user(&pool, uid).await;
    let store = PgFileStore::new(pool);

    let base = Utc::now();
    for (i, name) in ["alpha.txt", "beta.TXT", "gamma.md"].iter().enumerate() {
        let ts = base + chrono::Duration::seconds(i64::try_from(i).unwrap());
        store.create_file(rec(uid, name, None, ts)).await.unwrap();
    }
    let listed = store.list_files(Some(uid), 0, 50).await.unwrap();
    assert_eq!(listed.len(), 3);
    assert_eq!(listed[0].filename, "gamma.md");
    let paged = store.list_files(Some(uid), 1, 1).await.unwrap();
    assert_eq!(paged.len(), 1);
    assert_eq!(store.count_files(Some(uid)).await.unwrap(), 3);

    let hits = store
        .search_files(Some(uid), "*.txt", 0, 100)
        .await
        .unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].filename, "beta.TXT");
    assert!(store
        .search_files(Some(uid), "*.pdf", 0, 100)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        store
            .search_files(Some(uid), "*", 0, 2)
            .await
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn pg_file_rename_and_status_machine() {
    let url = crate::require_db!();
    let pool = setup(&url).await;
    let uid = Uuid::now_v7();
    insert_test_user(&pool, uid).await;
    let store = PgFileStore::new(pool);

    let created = store
        .create_file(rec(uid, "a.txt", None, Utc::now()))
        .await
        .unwrap();
    let renamed = store
        .rename_file(created.id, "b.txt")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(renamed.filename, "b.txt");
    assert_eq!(renamed.meta.unwrap()["name"], "b.txt");
    assert!(store
        .rename_file(Uuid::now_v7(), "x")
        .await
        .unwrap()
        .is_none());

    // pending -> processing -> error (stores meta.error) -> retry clears -> ready
    let p = store
        .update_content_status(created.id, ContentStatus::Processing, None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(p.content_status, ContentStatus::Processing);
    let e = store
        .update_content_status(created.id, ContentStatus::Error, Some("boom"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(e.content_status, ContentStatus::Error);
    assert_eq!(e.meta.as_ref().unwrap()["error"], "boom");
    let retry = store
        .update_content_status(created.id, ContentStatus::Processing, None)
        .await
        .unwrap()
        .unwrap();
    assert!(retry.meta.as_ref().unwrap().get("error").is_none());
    assert_eq!(retry.meta.as_ref().unwrap()["name"], "b.txt");
    let ready = store
        .update_content_status(created.id, ContentStatus::Ready, None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ready.content_status, ContentStatus::Ready);
    // ready is terminal
    assert!(store
        .update_content_status(created.id, ContentStatus::Processing, None)
        .await
        .is_err());
    assert!(store
        .update_content_status(Uuid::now_v7(), ContentStatus::Processing, None)
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn pg_file_blob_and_extracted_content_roundtrip() {
    let url = crate::require_db!();
    let pool = setup(&url).await;
    let uid = Uuid::now_v7();
    insert_test_user(&pool, uid).await;
    let store = PgFileStore::new(pool);

    let now = Utc::now();
    let record = rec(uid, "notes.md", Some("bh"), now);
    let id = record.id;
    let created = store
        .create_file_with_blob(record, b"# Notes\nbody")
        .await
        .unwrap();
    assert_eq!(created.id, id);
    assert_eq!(
        store.get_file_blob(id).await.unwrap().as_deref(),
        Some(&b"# Notes\nbody"[..])
    );
    assert!(store.get_file_blob(Uuid::now_v7()).await.unwrap().is_none());

    // A row created without bytes has no blob.
    let plain = store
        .create_file(rec(uid, "plain.txt", None, now))
        .await
        .unwrap();
    assert!(store.get_file_blob(plain.id).await.unwrap().is_none());

    // Extracted text lands in meta.content (the retrieval seam).
    let with_content = store
        .set_file_content(id, Some("# Notes\nbody"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        with_content.meta.as_ref().unwrap()["content"],
        "# Notes\nbody"
    );
    assert_eq!(with_content.meta.as_ref().unwrap()["name"], "notes.md");
    let cleared = store.set_file_content(id, None).await.unwrap().unwrap();
    assert!(cleared.meta.as_ref().unwrap().get("content").is_none());
    assert!(store
        .set_file_content(Uuid::now_v7(), Some("x"))
        .await
        .unwrap()
        .is_none());

    // Deleting the row drops its blob with it.
    assert!(store.delete_file(id).await.unwrap());
    assert!(store.get_file_blob(id).await.unwrap().is_none());
}

#[tokio::test]
async fn pg_file_delete() {
    let url = crate::require_db!();
    let pool = setup(&url).await;
    let uid = Uuid::now_v7();
    insert_test_user(&pool, uid).await;
    let store = PgFileStore::new(pool);

    let created = store
        .create_file(rec(uid, "a.txt", None, Utc::now()))
        .await
        .unwrap();
    assert!(store.delete_file(created.id).await.unwrap());
    assert!(store.get_file(created.id).await.unwrap().is_none());
    assert!(!store.delete_file(created.id).await.unwrap());
    // delete_all_files is not exercised here: it empties the shared table
    // while sibling PG tests run in parallel (mock store covers it).
}
