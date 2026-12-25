-- Migration 0004: files blob storage (Wave E files lane, integrator-numbered
-- from lane DDL). Additive-only: raw uploaded bytes are persisted in a
-- nullable bytea column so knowledge retrieval can extract/index text.
-- Legacy rows stay NULL (no backfill yet); `path` remains NULL — the server
-- holds blobs in Postgres, not the filesystem.

ALTER TABLE files ADD COLUMN IF NOT EXISTS blob bytea;
