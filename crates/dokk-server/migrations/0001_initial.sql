-- Migration 0001: initial Dokk schema (fresh, no OWUI migration).
-- All timestamps timestamptz; all user_id columns real FKs with deliberate
-- ON DELETE behaviour; uuid PKs with DB default gen_random_uuid().
-- childrenIds never stored — derived from parent_id at read time.
-- Private-by-default: access_grants required for visibility beyond owner.
-- Reference: docs/plans/owned-server-v0.md §Schema 0001.

CREATE EXTENSION IF NOT EXISTS vector;

-- ── users ────────────────────────────────────────────────────────────
CREATE TABLE users (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    email           text NOT NULL UNIQUE,
    name            text NOT NULL,
    role            text NOT NULL DEFAULT 'pending'
                        CHECK (role IN ('admin', 'user', 'pending')),
    profile_image_url text,
    settings        jsonb,
    archived_at     timestamptz
);

-- ── credentials ──────────────────────────────────────────────────────
CREATE TABLE credentials (
    user_id         uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    password_hash   text NOT NULL,
    mfa             jsonb,
    version         integer NOT NULL DEFAULT 1
);

-- ── api_keys ─────────────────────────────────────────────────────────
-- Multiple named keys per user (OWUI has one replace-on-insert). SHA-256
-- hashed at rest. Hint and name are for user identification.
CREATE TABLE api_keys (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    key_hash        text NOT NULL,
    hint            text,          -- e.g. "sk-...abc"
    name            text,
    expires_at      timestamptz,
    last_used_at    timestamptz,
    revoked_at      timestamptz,
    created_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_api_keys_user_id ON api_keys(user_id);

-- ── sessions ─────────────────────────────────────────────────────────
-- user_id nullable for pending PKCE sessions. token_hash + refresh_token_hash
-- for access/refresh token lookup. data jsonb holds session-scoped metadata.
CREATE TABLE sessions (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         uuid REFERENCES users(id) ON DELETE CASCADE,
    token_hash      text,
    refresh_token_hash text,
    data            jsonb,
    expires_at      timestamptz NOT NULL,
    idle_timeout_sec integer,
    created_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_sessions_user_id ON sessions(user_id);
CREATE INDEX ix_sessions_expires ON sessions(expires_at);

-- ── folders ──────────────────────────────────────────────────────────
CREATE TABLE folders (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    parent_id       uuid REFERENCES folders(id) ON DELETE SET NULL,
    name            text NOT NULL,
    is_expanded     boolean NOT NULL DEFAULT true,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_folders_user_id ON folders(user_id);

-- ── chats ────────────────────────────────────────────────────────────
-- chat jsonb holds config only (models/params/options) — no history.
-- current_message_id points to the active branch tip; childrenIds derived
-- from messages.parent_id at read time.
CREATE TABLE chats (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title           text,
    chat            jsonb,
    current_message_id uuid,
    folder_id       uuid REFERENCES folders(id) ON DELETE SET NULL,
    share_id        uuid UNIQUE,
    archived_at     timestamptz,
    meta            jsonb,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_chats_user_id ON chats(user_id);
CREATE INDEX ix_chats_folder_id ON chats(folder_id);
CREATE INDEX ix_chats_user_updated ON chats(user_id, updated_at DESC);
CREATE INDEX ix_chats_user_archived ON chats(user_id, archived_at);

-- ── messages ─────────────────────────────────────────────────────────
-- Normalized DAG: one row per message, parent_id edge, childrenIds derived.
-- content is jsonb (string-or-blocks OR-shape kept for wire v1).
CREATE TABLE messages (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    chat_id         uuid NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    user_id         uuid REFERENCES users(id) ON DELETE SET NULL,
    parent_id       uuid REFERENCES messages(id) ON DELETE SET NULL,
    role            text NOT NULL,
    content         jsonb,
    output          jsonb,
    model_id        text,
    files           jsonb,
    sources         jsonb,
    meta            jsonb,
    usage           jsonb,
    error           jsonb,
    status_history  jsonb,
    done            boolean,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_messages_chat_id ON messages(chat_id);
CREATE INDEX ix_messages_parent_id ON messages(parent_id);
CREATE INDEX ix_messages_chat_created ON messages(chat_id, created_at);

-- ── models ───────────────────────────────────────────────────────────
-- Workspace models = subagents (rule 5).
CREATE TABLE models (
    id              text PRIMARY KEY,
    user_id         uuid REFERENCES users(id) ON DELETE CASCADE,
    base_model_id   text,
    name            text,
    meta            jsonb,
    params          jsonb,
    is_active       boolean NOT NULL DEFAULT true,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_models_user_id ON models(user_id);

-- ── tags ─────────────────────────────────────────────────────────────
CREATE TABLE tags (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name            text NOT NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE(user_id, name)
);
CREATE INDEX ix_tags_user_id ON tags(user_id);

-- ── resource_tags ────────────────────────────────────────────────────
-- Polymorphic join: every taggable resource type.
CREATE TABLE resource_tags (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    resource_type   text NOT NULL CHECK (resource_type IN ('chat', 'note', 'task')),
    resource_id     uuid NOT NULL,
    tag_id          uuid NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_resource_tags_user_tag ON resource_tags(user_id, tag_id);
CREATE INDEX ix_resource_tags_resource ON resource_tags(resource_type, resource_id);

-- ── resource_pins ────────────────────────────────────────────────────
-- One pin mechanism for all resource types (incl. chat — OWUI has a
-- separate pinned bool on chats which Dokk normalises here).
CREATE TABLE resource_pins (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    resource_type   text NOT NULL CHECK (resource_type IN ('chat', 'folder', 'note', 'canvas', 'artifact')),
    resource_id     uuid NOT NULL,
    ordinal         integer NOT NULL DEFAULT 0,
    pinned_at       timestamptz NOT NULL DEFAULT now(),
    UNIQUE(user_id, resource_type, resource_id)
);
CREATE INDEX ix_resource_pins_user ON resource_pins(user_id);
CREATE INDEX ix_resource_pins_resource ON resource_pins(resource_type, resource_id);

-- ── groups ───────────────────────────────────────────────────────────
CREATE TABLE groups (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    parent_group_id uuid REFERENCES groups(id) ON DELETE SET NULL,
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name            text NOT NULL,
    description     text,
    permissions     jsonb,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_groups_parent ON groups(parent_group_id);

CREATE TABLE group_members (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    group_id        uuid NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_group_members_group ON group_members(group_id);
CREATE INDEX ix_group_members_user ON group_members(user_id);

-- ── access_grants ────────────────────────────────────────────────────
-- Native access control from day one (OWUI stores access_control in jsonb).
CREATE TABLE access_grants (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    resource_type   text NOT NULL CHECK (resource_type IN ('knowledge', 'model', 'prompt', 'tool', 'note', 'channel', 'file')),
    resource_id     uuid NOT NULL,
    principal_type  text NOT NULL CHECK (principal_type IN ('user', 'group', 'anyone')),
    principal_id    text NOT NULL,   -- user_id, group_id, or '*' for anyone
    permission      text NOT NULL CHECK (permission IN ('read', 'write')),
    created_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE(resource_type, resource_id, principal_type, principal_id, permission)
);
CREATE INDEX ix_access_grants_resource ON access_grants(resource_type, resource_id);

-- ── files ────────────────────────────────────────────────────────────
-- Extracted content OUT of the row (OWUI stores file.data as blob).
CREATE TABLE files (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    hash            text,
    filename        text NOT NULL,
    path            text,
    content_status  text NOT NULL DEFAULT 'pending'
                        CHECK (content_status IN ('pending', 'processing', 'ready', 'error')),
    meta            jsonb,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_files_user_id ON files(user_id);
CREATE INDEX ix_files_hash ON files(hash);

-- ── knowledge ────────────────────────────────────────────────────────
CREATE TABLE knowledge (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name            text NOT NULL,
    description     text,
    meta            jsonb,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_knowledge_user_id ON knowledge(user_id);

-- ── knowledge_directories ────────────────────────────────────────────
CREATE TABLE knowledge_directories (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    knowledge_id    uuid NOT NULL REFERENCES knowledge(id) ON DELETE CASCADE,
    parent_id       uuid REFERENCES knowledge_directories(id) ON DELETE CASCADE,
    name            text NOT NULL,
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE(knowledge_id, parent_id, name)
);
CREATE INDEX ix_knowledge_dirs_knowledge ON knowledge_directories(knowledge_id);
CREATE INDEX ix_knowledge_dirs_parent ON knowledge_directories(parent_id);

-- ── knowledge_files ──────────────────────────────────────────────────
CREATE TABLE knowledge_files (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    knowledge_id    uuid NOT NULL REFERENCES knowledge(id) ON DELETE CASCADE,
    file_id         uuid NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    directory_id    uuid REFERENCES knowledge_directories(id) ON DELETE SET NULL,
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_knowledge_files_knowledge ON knowledge_files(knowledge_id);
CREATE INDEX ix_knowledge_files_directory ON knowledge_files(directory_id);

-- ── knowledge_chunks ─────────────────────────────────────────────────
-- Chroma replacement: pgvector vector(384) for BAAI/bge-small-en-v1.5.
CREATE TABLE knowledge_chunks (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    file_id         uuid NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    knowledge_id    uuid NOT NULL REFERENCES knowledge(id) ON DELETE CASCADE,
    chunk_index     integer NOT NULL,
    content         text NOT NULL,
    embedding       vector(384),
    created_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_knowledge_chunks_file ON knowledge_chunks(file_id);
CREATE INDEX ix_knowledge_chunks_knowledge ON knowledge_chunks(knowledge_id);

-- ── prompts ──────────────────────────────────────────────────────────
-- Command is unique per user (the invocation name). version_id points to
-- the active prompt_history entry.
CREATE TABLE prompts (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    command         text NOT NULL,
    name            text,
    content         text NOT NULL,
    data            jsonb,
    meta            jsonb,
    is_active       boolean NOT NULL DEFAULT true,
    version_id      uuid,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE(user_id, command)
);
CREATE INDEX ix_prompts_user_id ON prompts(user_id);

-- ── prompt_history ───────────────────────────────────────────────────
CREATE TABLE prompt_history (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    prompt_id       uuid NOT NULL REFERENCES prompts(id) ON DELETE CASCADE,
    parent_id       uuid REFERENCES prompt_history(id) ON DELETE SET NULL,
    snapshot        jsonb NOT NULL,
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    commit_message  text,
    created_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_prompt_history_prompt ON prompt_history(prompt_id);

-- ── tool_servers ─────────────────────────────────────────────────────
-- MCP-native tool servers (Python tools/functions are NOT ported).
CREATE TABLE tool_servers (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name            text NOT NULL,
    url             text NOT NULL,
    config          jsonb,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_tool_servers_user_id ON tool_servers(user_id);

-- ── connections ──────────────────────────────────────────────────────
-- Provider connectors: openai, ollama, mcp, etc.
CREATE TABLE connections (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind            text NOT NULL CHECK (kind IN ('openai', 'ollama', 'mcp')),
    url             text NOT NULL,
    key_hash        text,
    config          jsonb,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_connections_user_id ON connections(user_id);

-- ── chat_files ───────────────────────────────────────────────────────
CREATE TABLE chat_files (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    chat_id         uuid NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    message_id      uuid REFERENCES messages(id) ON DELETE SET NULL,
    file_id         uuid NOT NULL REFERENCES files(id) ON DELETE CASCADE,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_chat_files_chat ON chat_files(chat_id);
CREATE INDEX ix_chat_files_file ON chat_files(file_id);

-- ── shared_chats ─────────────────────────────────────────────────────
CREATE TABLE shared_chats (
    id              uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    chat_id         uuid NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    user_id         uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title           text,
    chat            jsonb,          -- snapshot of chat JSON at share time
    share_mode      text NOT NULL DEFAULT 'view'
                        CHECK (share_mode IN ('view', 'edit')),
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_shared_chats_chat ON shared_chats(chat_id);

-- ── config ───────────────────────────────────────────────────────────
-- Global key-value settings.
CREATE TABLE config (
    key             text PRIMARY KEY,
    value           jsonb NOT NULL,
    updated_at      timestamptz
);