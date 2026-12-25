-- Migration 0003: Wave D knowledge lane (integrator-numbered from lane DDL).
-- Additive-only: pgvector HNSW cosine index for retrieval + uniqueness
-- the store code relies on for race-safe ON CONFLICT DO NOTHING. Migration
-- 0001 already created the tables and the embedding vector(384) column;
-- 0003 only indexes them (PG tests pass without it via pre-checks + seq scan).

CREATE INDEX IF NOT EXISTS ix_knowledge_chunks_embedding_hnsw
    ON knowledge_chunks USING hnsw (embedding vector_cosine_ops);

CREATE UNIQUE INDEX IF NOT EXISTS ux_knowledge_files_knowledge_file
    ON knowledge_files (knowledge_id, file_id);

CREATE UNIQUE INDEX IF NOT EXISTS ux_knowledge_chunks_knowledge_file_index
    ON knowledge_chunks (knowledge_id, file_id, chunk_index);

-- NULL parent_id (top-level) rows are distinct under the 0001 UNIQUE, so
-- fold NULLs to the nil uuid to make top-level directory names unique too.
CREATE UNIQUE INDEX IF NOT EXISTS ux_knowledge_directories_level_name
    ON knowledge_directories (knowledge_id, COALESCE(parent_id, '00000000-0000-0000-0000-000000000000'::uuid), name);
