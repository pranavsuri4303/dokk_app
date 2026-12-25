#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::error::ServerError;

/// pgvector column width (`knowledge_chunks.embedding vector(384)`, migration 0001;
/// vendor default is `all-MiniLM-L6-v2`, `config.py:1041`).
pub const EMBEDDING_DIM: usize = 384;

/// A chunk to persist, already embedded.
#[derive(Debug, Clone, PartialEq)]
pub struct NewChunk {
    pub file_id: Uuid,
    pub knowledge_id: Uuid,
    pub chunk_index: i32,
    pub content: String,
    pub embedding: Vec<f32>,
}

/// A stored chunk row (embedding omitted from the record).
#[derive(Debug, Clone, PartialEq)]
pub struct KnowledgeChunkRecord {
    pub id: Uuid,
    pub file_id: Uuid,
    pub knowledge_id: Uuid,
    pub chunk_index: i32,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

/// One vector-search hit. `score` uses the vendor pgvector normalization
/// `(2 - cosine_distance) / 2` mapped to `[0, 1]`
/// (`retrieval/vector/dbs/pgvector.py:579-581`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChunkHit {
    pub chunk_id: Uuid,
    pub file_id: Uuid,
    pub knowledge_id: Uuid,
    pub chunk_index: i32,
    pub content: String,
    pub score: f64,
}

#[derive(Debug, Clone)]
pub struct ChunkSearch {
    pub knowledge_ids: Vec<Uuid>,
    pub embedding: Vec<f32>,
    pub limit: i64,
}

#[async_trait]
pub trait KnowledgeChunkStore: Send + Sync {
    /// Replace every chunk for one file in one knowledge base.
    async fn replace_file_chunks(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
        chunks: Vec<NewChunk>,
    ) -> Result<usize, ServerError>;
    async fn delete_file_chunks(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
    ) -> Result<u64, ServerError>;
    async fn delete_knowledge_chunks(&self, knowledge_id: Uuid) -> Result<u64, ServerError>;
    /// Nearest chunks across `knowledge_ids`, highest score first.
    async fn search_chunks(&self, search: &ChunkSearch) -> Result<Vec<ChunkHit>, ServerError>;
    async fn count_chunks(&self, knowledge_id: Uuid) -> Result<i64, ServerError>;
}
