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
    insert_test_user, migrated_test_pool, PgFileStore, PgKnowledgeChunkStore, PgKnowledgeStore,
};
use crate::knowledge::embedder::embed_text;
use crate::store::knowledge::{KnowledgeRecord, KnowledgeStore};
use crate::store::knowledge_chunks::{ChunkSearch, KnowledgeChunkStore, NewChunk, EMBEDDING_DIM};
use crate::store::{ContentStatus, FileRecord, FileStore};

async fn setup() -> Option<PgPool> {
    let url = crate::infra::database_url_for_tests()?;
    Some(migrated_test_pool(&url).await)
}

fn kb(user: Uuid, name: &str, updated: i64) -> KnowledgeRecord {
    KnowledgeRecord {
        id: Uuid::now_v7(),
        user_id: user,
        name: name.to_string(),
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

fn new_chunk(kb_id: Uuid, file_id: Uuid, index: i32, text: &str) -> NewChunk {
    NewChunk {
        file_id,
        knowledge_id: kb_id,
        chunk_index: index,
        content: text.to_string(),
        embedding: embed_text(text),
    }
}

#[tokio::test]
async fn pg_knowledge_chunks_pgvector_search() {
    let Some(pool) = setup().await else { return };
    let owner = Uuid::now_v7();
    insert_test_user(&pool, owner).await;
    let kb_store = PgKnowledgeStore::new(pool.clone());
    let chunks = PgKnowledgeChunkStore::new(pool.clone());
    let k1 = kb_store
        .create_knowledge(kb(owner, "rag1", 10))
        .await
        .unwrap();
    let k2 = kb_store
        .create_knowledge(kb(owner, "rag2", 20))
        .await
        .unwrap();
    let f1 = file(&pool, owner, "a.txt").await;
    let f2 = file(&pool, owner, "b.txt").await;

    assert_eq!(
        chunks
            .replace_file_chunks(
                k1.id,
                f1.id,
                vec![
                    new_chunk(k1.id, f1.id, 0, "alpha rocket engine"),
                    new_chunk(k1.id, f1.id, 1, "beta ocean garden"),
                ]
            )
            .await
            .unwrap(),
        2
    );
    assert_eq!(chunks.count_chunks(k1.id).await.unwrap(), 2);
    assert_eq!(
        chunks
            .replace_file_chunks(
                k1.id,
                f1.id,
                vec![new_chunk(k1.id, f1.id, 0, "alpha rocket engine")]
            )
            .await
            .unwrap(),
        1
    );
    assert_eq!(chunks.count_chunks(k1.id).await.unwrap(), 1);
    chunks
        .replace_file_chunks(
            k2.id,
            f2.id,
            vec![new_chunk(k2.id, f2.id, 0, "rocket garden")],
        )
        .await
        .unwrap();

    let hits = chunks
        .search_chunks(&ChunkSearch {
            knowledge_ids: vec![k1.id],
            embedding: embed_text("rocket"),
            limit: 5,
        })
        .await
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].file_id, f1.id);
    assert!(hits[0].content.contains("rocket"));
    assert!(hits[0].score > 0.0 && hits[0].score <= 1.0);

    let both = chunks
        .search_chunks(&ChunkSearch {
            knowledge_ids: vec![k1.id, k2.id],
            embedding: embed_text("rocket"),
            limit: 5,
        })
        .await
        .unwrap();
    assert_eq!(both.len(), 2);
    assert!(both[0].score >= both[1].score);
    let limited = chunks
        .search_chunks(&ChunkSearch {
            knowledge_ids: vec![k1.id, k2.id],
            embedding: embed_text("rocket"),
            limit: 1,
        })
        .await
        .unwrap();
    assert_eq!(limited.len(), 1);

    assert!(chunks
        .search_chunks(&ChunkSearch {
            knowledge_ids: vec![],
            embedding: embed_text("rocket"),
            limit: 5,
        })
        .await
        .unwrap()
        .is_empty());
    assert!(chunks
        .search_chunks(&ChunkSearch {
            knowledge_ids: vec![k1.id],
            embedding: vec![0.0; EMBEDDING_DIM - 1],
            limit: 5,
        })
        .await
        .is_err());
    assert!(chunks
        .replace_file_chunks(
            k1.id,
            f1.id,
            vec![NewChunk {
                file_id: f1.id,
                knowledge_id: k1.id,
                chunk_index: 0,
                content: "bad".into(),
                embedding: vec![0.0; 4],
            }]
        )
        .await
        .is_err());

    assert_eq!(chunks.delete_file_chunks(k1.id, f1.id).await.unwrap(), 1);
    assert_eq!(chunks.count_chunks(k1.id).await.unwrap(), 0);
    assert_eq!(chunks.delete_knowledge_chunks(k2.id).await.unwrap(), 1);
    assert_eq!(chunks.count_chunks(k2.id).await.unwrap(), 0);
    let _ = kb_store.delete_knowledge(k1.id).await;
    let _ = kb_store.delete_knowledge(k2.id).await;
}
