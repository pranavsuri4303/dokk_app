#![allow(
    missing_docs,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::unwrap_used,
    clippy::assert_is_empty
)]
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::infra::MockKnowledgeChunkStore;
use crate::knowledge::embedder::{
    embed_text, validate_embeddings, DeterministicEmbedder, Embedder, OllamaEmbedder,
};
use crate::knowledge::retrieval::{
    chunk_text, file_text, RetrievalService, DEFAULT_CHUNK_OVERLAP, DEFAULT_CHUNK_SIZE,
};
use crate::store::knowledge_chunks::{KnowledgeChunkStore, EMBEDDING_DIM};
use crate::store::{ContentStatus, FileRecord};

fn file_with_content(content: Option<&str>) -> FileRecord {
    let meta = content.map(|c| json!({"name": "notes.txt", "content": c}));
    FileRecord {
        id: Uuid::now_v7(),
        user_id: Uuid::now_v7(),
        hash: None,
        filename: "notes.txt".into(),
        path: None,
        content_status: ContentStatus::Ready,
        meta,
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    }
}

#[test]
fn chunk_text_splits_with_overlap_on_char_boundaries() {
    assert!(chunk_text("", 10, 2).is_empty());
    assert!(chunk_text("   \n ", 10, 2).is_empty());
    assert_eq!(chunk_text("hello", 10, 2), vec!["hello".to_string()]);
    let text = "abcdefghij";
    let chunks = chunk_text(text, 5, 2);
    assert_eq!(chunks, vec!["abcde", "defgh", "ghij"]);
    let multibyte = "éééééé";
    let chunks = chunk_text(multibyte, 4, 1);
    assert_eq!(chunks.len(), 2);
    assert_eq!(chunks[0].chars().count(), 4);
    assert_eq!(
        chunk_text(
            &"x".repeat(DEFAULT_CHUNK_SIZE + 1),
            DEFAULT_CHUNK_SIZE,
            DEFAULT_CHUNK_OVERLAP
        )
        .len(),
        2
    );
}

#[test]
fn file_text_reads_meta_content_shapes() {
    assert!(file_text(&file_with_content(None)).is_none());
    assert_eq!(
        file_text(&file_with_content(Some("hello"))).as_deref(),
        Some("hello")
    );
    let mut file = file_with_content(None);
    file.meta = Some(json!({"data": {"content": "nested"}}));
    assert_eq!(file_text(&file).as_deref(), Some("nested"));
    file.meta = Some(json!({"content": "  "}));
    assert!(file_text(&file).is_none());
}

#[test]
fn validate_embeddings_rejects_bad_count_and_dims() {
    let good = vec![vec![0.1_f32; EMBEDDING_DIM]];
    assert!(validate_embeddings(good.clone(), 1).is_ok());
    assert!(validate_embeddings(good.clone(), 2).is_err());
    assert!(validate_embeddings(vec![vec![0.1; EMBEDDING_DIM - 1]], 1).is_err());
}

async fn embed_handler(
    State(captured): State<Arc<Mutex<Vec<Value>>>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let count = body["input"].as_array().map_or(1, Vec::len);
    captured.lock().unwrap().push(body);
    Json(json!({"embeddings": vec![vec![0.25_f32; EMBEDDING_DIM]; count]}))
}

#[tokio::test]
async fn ollama_embedder_posts_embed_request_and_reads_embeddings() {
    let captured = Arc::new(Mutex::new(Vec::new()));
    let app = Router::new()
        .route("/api/embed", post(embed_handler))
        .with_state(captured.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let embedder = OllamaEmbedder::new(format!("http://{addr}"), "all-minilm");
    let out = embedder
        .embed(&["first".to_string(), "second".to_string()])
        .await
        .unwrap();
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].len(), EMBEDDING_DIM);
    let body = captured.lock().unwrap()[0].clone();
    assert_eq!(body["model"], "all-minilm");
    assert_eq!(body["input"][0], "first");
    assert!(embedder.embed(&[]).await.unwrap().is_empty());
    server.abort();

    // Unreachable endpoint surfaces as a downstream error.
    let dead = OllamaEmbedder::new("http://127.0.0.1:1", "all-minilm");
    assert!(dead.embed(&["x".to_string()]).await.is_err());
}

#[tokio::test]
async fn retrieval_service_indexes_and_ranks_chunks() {
    let chunks = Arc::new(MockKnowledgeChunkStore::default());
    let service = RetrievalService::new(chunks.clone(), Arc::new(DeterministicEmbedder));
    let kb = Uuid::now_v7();
    let alpha = file_with_content(Some("alpha alpha rocket"));
    let beta = file_with_content(Some("beta ocean garden"));
    assert_eq!(service.index_file(kb, &alpha).await.unwrap(), 1);
    assert_eq!(service.index_file(kb, &beta).await.unwrap(), 1);
    assert_eq!(chunks.count_chunks(kb).await.unwrap(), 2);

    let hits = service.retrieve(&[kb], "rocket", 5).await.unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].file_id, alpha.id);
    assert_eq!(hits[0].content, "alpha alpha rocket");
    assert!(hits[0].score > hits[1].score);

    assert!(service.retrieve(&[kb], "   ", 5).await.unwrap().is_empty());
    assert!(service.retrieve(&[], "rocket", 5).await.unwrap().is_empty());
    assert!(service
        .retrieve(&[kb], "rocket", 0)
        .await
        .unwrap()
        .is_empty());

    // Re-indexing replaces the file's chunks; content-less files store none.
    assert_eq!(
        service
            .index_file(kb, &file_with_content(Some("gamma")))
            .await
            .unwrap(),
        1
    );
    assert_eq!(service.remove_file(kb, alpha.id).await.unwrap(), 1);
    assert_eq!(
        service
            .index_file(kb, &file_with_content(None))
            .await
            .unwrap(),
        0
    );
    assert_eq!(service.clear_knowledge(kb).await.unwrap(), 2);
}

struct WrongDimEmbedder;

#[async_trait::async_trait]
impl Embedder for WrongDimEmbedder {
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, crate::error::ServerError> {
        Ok(texts.iter().map(|_| vec![0.0_f32; 8]).collect())
    }
}

#[tokio::test]
async fn retrieval_service_rejects_mismatched_embedding_dims() {
    let chunks = Arc::new(MockKnowledgeChunkStore::default());
    let service = RetrievalService::new(chunks, Arc::new(WrongDimEmbedder));
    let kb = Uuid::now_v7();
    let file = file_with_content(Some("some text"));
    assert!(service.index_file(kb, &file).await.is_err());
    assert!(service.retrieve(&[kb], "query", 3).await.is_err());
    assert_eq!(embed_text("hello").len(), EMBEDDING_DIM);
}
