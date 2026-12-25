#![allow(missing_docs, clippy::missing_errors_doc, clippy::missing_panics_doc)]
use std::sync::Arc;

use uuid::Uuid;

use crate::error::ServerError;
use crate::knowledge::embedder::Embedder;
use crate::store::knowledge_chunks::{
    ChunkHit, ChunkSearch, KnowledgeChunkStore, NewChunk, EMBEDDING_DIM,
};
use crate::store::FileRecord;

/// Vendor chunk defaults `rag.chunk_size = 1024`, `rag.chunk_overlap = 100`
/// (`config.py:1111-1115`; chars, approximating the `MiniLM` 256-token window).
pub const DEFAULT_CHUNK_SIZE: usize = 1024;
pub const DEFAULT_CHUNK_OVERLAP: usize = 100;

/// Split text into overlapping windows on char boundaries; empty/blank → none.
#[must_use]
pub fn chunk_text(text: &str, chunk_size: usize, overlap: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() || chunk_size == 0 {
        return Vec::new();
    }
    let overlap = overlap.min(chunk_size.saturating_sub(1));
    let step = chunk_size - overlap;
    let mut out = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let end = (start + chunk_size).min(chars.len());
        let chunk: String = chars[start..end].iter().collect();
        if !chunk.trim().is_empty() {
            out.push(chunk);
        }
        if end == chars.len() {
            break;
        }
        start += step;
    }
    out
}

/// File text for indexing. Uploaded files keep metadata in `meta`; extracted text
/// is expected at `meta.content` (or `meta.data.content`).
#[must_use]
pub fn file_text(file: &FileRecord) -> Option<String> {
    let meta = file.meta.as_ref()?;
    meta.get("content")
        .and_then(serde_json::Value::as_str)
        .or_else(|| {
            meta.get("data")
                .and_then(|d| d.get("content"))
                .and_then(serde_json::Value::as_str)
        })
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
}

/// Index + query service over the chunk store (vendor save/query collection
/// split, `routers/retrieval.py:1673+` / `retrieval/utils.py:664+`).
pub struct RetrievalService {
    chunks: Arc<dyn KnowledgeChunkStore>,
    embedder: Arc<dyn Embedder>,
}

impl RetrievalService {
    #[must_use]
    pub fn new(chunks: Arc<dyn KnowledgeChunkStore>, embedder: Arc<dyn Embedder>) -> Self {
        Self { chunks, embedder }
    }

    /// Chunk + embed a file's text and replace its stored chunks.
    pub async fn index_file(
        &self,
        knowledge_id: Uuid,
        file: &FileRecord,
    ) -> Result<usize, ServerError> {
        let Some(text) = file_text(file) else {
            return self
                .chunks
                .replace_file_chunks(knowledge_id, file.id, Vec::new())
                .await;
        };
        let pieces = chunk_text(&text, DEFAULT_CHUNK_SIZE, DEFAULT_CHUNK_OVERLAP);
        let embeddings = self.embedder.embed(&pieces).await?;
        if embeddings.len() != pieces.len() {
            return Err(ServerError::Downstream(format!(
                "embedding count mismatch: expected {}, got {}",
                pieces.len(),
                embeddings.len()
            )));
        }
        let mut new_chunks = Vec::with_capacity(pieces.len());
        for (index, (content, embedding)) in pieces.into_iter().zip(embeddings).enumerate() {
            if embedding.len() != EMBEDDING_DIM {
                return Err(ServerError::Downstream(format!(
                    "embedding dimension mismatch: expected {EMBEDDING_DIM}, got {}",
                    embedding.len()
                )));
            }
            new_chunks.push(NewChunk {
                file_id: file.id,
                knowledge_id,
                chunk_index: i32::try_from(index)
                    .map_err(|_| ServerError::Internal("chunk index overflow".into()))?,
                content,
                embedding,
            });
        }
        self.chunks
            .replace_file_chunks(knowledge_id, file.id, new_chunks)
            .await
    }

    pub async fn remove_file(&self, knowledge_id: Uuid, file_id: Uuid) -> Result<u64, ServerError> {
        self.chunks.delete_file_chunks(knowledge_id, file_id).await
    }

    pub async fn clear_knowledge(&self, knowledge_id: Uuid) -> Result<u64, ServerError> {
        self.chunks.delete_knowledge_chunks(knowledge_id).await
    }

    /// Vector search across `knowledge_ids`; highest score first.
    pub async fn retrieve(
        &self,
        knowledge_ids: &[Uuid],
        query: &str,
        limit: i64,
    ) -> Result<Vec<ChunkHit>, ServerError> {
        if query.trim().is_empty() || knowledge_ids.is_empty() || limit <= 0 {
            return Ok(Vec::new());
        }
        let embeddings = self.embedder.embed(&[query.to_string()]).await?;
        let embedding = embeddings
            .into_iter()
            .next()
            .ok_or_else(|| ServerError::Downstream("embedding response was empty".into()))?;
        if embedding.len() != EMBEDDING_DIM {
            return Err(ServerError::Downstream(format!(
                "embedding dimension mismatch: expected {EMBEDDING_DIM}, got {}",
                embedding.len()
            )));
        }
        self.chunks
            .search_chunks(&ChunkSearch {
                knowledge_ids: knowledge_ids.to_vec(),
                embedding,
                limit,
            })
            .await
    }
}
