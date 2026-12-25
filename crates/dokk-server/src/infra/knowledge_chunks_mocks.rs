#![allow(missing_docs)]
use std::sync::Mutex;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::error::ServerError;
use crate::store::knowledge_chunks::{
    ChunkHit, ChunkSearch, KnowledgeChunkRecord, KnowledgeChunkStore, NewChunk, EMBEDDING_DIM,
};

struct StoredChunk {
    id: Uuid,
    chunk: NewChunk,
    created_at: DateTime<Utc>,
}

#[derive(Default)]
pub struct MockKnowledgeChunkStore {
    chunks: Mutex<Vec<StoredChunk>>,
}

impl MockKnowledgeChunkStore {
    /// Stored chunks for one file, ordered by chunk index.
    ///
    /// # Panics
    ///
    /// Panics if the internal lock is poisoned.
    pub fn stored(&self, knowledge_id: Uuid, file_id: Uuid) -> Vec<KnowledgeChunkRecord> {
        let chunks = self.chunks.lock().unwrap();
        let mut out: Vec<_> = chunks
            .iter()
            .filter(|c| c.chunk.knowledge_id == knowledge_id && c.chunk.file_id == file_id)
            .map(|c| KnowledgeChunkRecord {
                id: c.id,
                file_id: c.chunk.file_id,
                knowledge_id: c.chunk.knowledge_id,
                chunk_index: c.chunk.chunk_index,
                content: c.chunk.content.clone(),
                created_at: c.created_at,
            })
            .collect();
        out.sort_by_key(|c| (c.chunk_index, c.id));
        out
    }
}

fn cosine_similarity(a: &[f32], b: &[f32]) -> f64 {
    let (mut dot, mut na, mut nb) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (f64::from(*x), f64::from(*y));
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na.sqrt() * nb.sqrt())
    }
}

fn validate_dims(
    knowledge_id: Uuid,
    file_id: Uuid,
    chunks: &[NewChunk],
) -> Result<(), ServerError> {
    for c in chunks {
        if c.embedding.len() != EMBEDDING_DIM
            || c.knowledge_id != knowledge_id
            || c.file_id != file_id
        {
            return Err(ServerError::InvalidRequest(format!(
                "chunk embedding must have {EMBEDDING_DIM} dimensions ({})",
                c.embedding.len()
            )));
        }
    }
    Ok(())
}

#[async_trait]
impl KnowledgeChunkStore for MockKnowledgeChunkStore {
    async fn replace_file_chunks(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
        chunks: Vec<NewChunk>,
    ) -> Result<usize, ServerError> {
        validate_dims(knowledge_id, file_id, &chunks)?;
        let count = chunks.len();
        let mut stored = self.chunks.lock().unwrap();
        stored.retain(|c| !(c.chunk.knowledge_id == knowledge_id && c.chunk.file_id == file_id));
        let now = Utc::now();
        for chunk in chunks {
            stored.push(StoredChunk {
                id: Uuid::now_v7(),
                chunk,
                created_at: now,
            });
        }
        Ok(count)
    }

    async fn delete_file_chunks(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
    ) -> Result<u64, ServerError> {
        let mut stored = self.chunks.lock().unwrap();
        let before = stored.len();
        stored.retain(|c| !(c.chunk.knowledge_id == knowledge_id && c.chunk.file_id == file_id));
        Ok(u64::try_from(before - stored.len()).unwrap_or(u64::MAX))
    }

    async fn delete_knowledge_chunks(&self, knowledge_id: Uuid) -> Result<u64, ServerError> {
        let mut stored = self.chunks.lock().unwrap();
        let before = stored.len();
        stored.retain(|c| c.chunk.knowledge_id != knowledge_id);
        Ok(u64::try_from(before - stored.len()).unwrap_or(u64::MAX))
    }

    async fn search_chunks(&self, search: &ChunkSearch) -> Result<Vec<ChunkHit>, ServerError> {
        if search.embedding.len() != EMBEDDING_DIM {
            return Err(ServerError::InvalidRequest(format!(
                "query embedding must have {EMBEDDING_DIM} dimensions ({})",
                search.embedding.len()
            )));
        }
        if search.knowledge_ids.is_empty() || search.limit <= 0 {
            return Ok(Vec::new());
        }
        let stored = self.chunks.lock().unwrap();
        let mut hits: Vec<ChunkHit> = stored
            .iter()
            .filter(|c| search.knowledge_ids.contains(&c.chunk.knowledge_id))
            .map(|c| {
                let cos = cosine_similarity(&c.chunk.embedding, &search.embedding);
                ChunkHit {
                    chunk_id: c.id,
                    file_id: c.chunk.file_id,
                    knowledge_id: c.chunk.knowledge_id,
                    chunk_index: c.chunk.chunk_index,
                    content: c.chunk.content.clone(),
                    score: f64::midpoint(1.0, cos),
                }
            })
            .collect();
        hits.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then(a.chunk_id.cmp(&b.chunk_id))
        });
        hits.truncate(usize::try_from(search.limit).unwrap_or(usize::MAX));
        Ok(hits)
    }

    async fn count_chunks(&self, knowledge_id: Uuid) -> Result<i64, ServerError> {
        let stored = self.chunks.lock().unwrap();
        Ok(i64::try_from(
            stored
                .iter()
                .filter(|c| c.chunk.knowledge_id == knowledge_id)
                .count(),
        )
        .unwrap_or(i64::MAX))
    }
}
