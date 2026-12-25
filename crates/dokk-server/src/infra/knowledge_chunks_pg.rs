#![allow(missing_docs)]
use async_trait::async_trait;
use chrono::Utc;
use pgvector::Vector;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::ServerError;
use crate::infra::knowledge_rows::ChunkHitRow;
use crate::store::knowledge_chunks::{
    ChunkHit, ChunkSearch, KnowledgeChunkStore, NewChunk, EMBEDDING_DIM,
};

#[allow(clippy::needless_pass_by_value)]
fn db_err(e: sqlx::Error) -> ServerError {
    ServerError::Database(e.to_string())
}

#[derive(Clone)]
pub struct PgKnowledgeChunkStore {
    pool: PgPool,
}

impl PgKnowledgeChunkStore {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn validate_dims(embedding_len: usize) -> Result<(), ServerError> {
    if embedding_len == EMBEDDING_DIM {
        Ok(())
    } else {
        Err(ServerError::InvalidRequest(format!(
            "embedding must have {EMBEDDING_DIM} dimensions ({embedding_len})"
        )))
    }
}

#[async_trait]
impl KnowledgeChunkStore for PgKnowledgeChunkStore {
    async fn replace_file_chunks(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
        chunks: Vec<NewChunk>,
    ) -> Result<usize, ServerError> {
        for c in &chunks {
            validate_dims(c.embedding.len())?;
        }
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query("DELETE FROM knowledge_chunks WHERE knowledge_id = $1 AND file_id = $2")
            .bind(knowledge_id)
            .bind(file_id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        let now = Utc::now();
        let count = chunks.len();
        for chunk in chunks {
            let vector = Vector::from(chunk.embedding);
            sqlx::query(
                "INSERT INTO knowledge_chunks (id, file_id, knowledge_id, chunk_index, content, embedding, created_at) VALUES ($1, $2, $3, $4, $5, $6, $7)",
            )
            .bind(Uuid::now_v7())
            .bind(file_id)
            .bind(knowledge_id)
            .bind(chunk.chunk_index)
            .bind(&chunk.content)
            .bind(&vector)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        }
        tx.commit().await.map_err(db_err)?;
        Ok(count)
    }

    async fn delete_file_chunks(
        &self,
        knowledge_id: Uuid,
        file_id: Uuid,
    ) -> Result<u64, ServerError> {
        let res =
            sqlx::query("DELETE FROM knowledge_chunks WHERE knowledge_id = $1 AND file_id = $2")
                .bind(knowledge_id)
                .bind(file_id)
                .execute(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(res.rows_affected())
    }

    async fn delete_knowledge_chunks(&self, knowledge_id: Uuid) -> Result<u64, ServerError> {
        let res = sqlx::query("DELETE FROM knowledge_chunks WHERE knowledge_id = $1")
            .bind(knowledge_id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(res.rows_affected())
    }

    async fn search_chunks(&self, search: &ChunkSearch) -> Result<Vec<ChunkHit>, ServerError> {
        validate_dims(search.embedding.len())?;
        if search.knowledge_ids.is_empty() || search.limit <= 0 {
            return Ok(Vec::new());
        }
        let vector = Vector::from(search.embedding.clone());
        let rows = sqlx::query_as::<_, ChunkHitRow>(
            "SELECT id AS chunk_id, file_id, knowledge_id, chunk_index, content, (2.0 - (embedding <=> $1)::float8) / 2.0 AS score FROM knowledge_chunks WHERE knowledge_id = ANY($2) AND embedding IS NOT NULL ORDER BY embedding <=> $1, id ASC LIMIT $3",
        )
        .bind(&vector)
        .bind(search.knowledge_ids.clone())
        .bind(search.limit)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn count_chunks(&self, knowledge_id: Uuid) -> Result<i64, ServerError> {
        sqlx::query_scalar("SELECT COUNT(*) FROM knowledge_chunks WHERE knowledge_id = $1")
            .bind(knowledge_id)
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)
    }
}
