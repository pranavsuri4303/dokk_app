-- Wave 2 agentic capabilities: MCP servers, workspaces, compaction, aux-model prefs.
-- Forward-only; never edit landed migrations.

CREATE TABLE mcp_servers (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name        text NOT NULL,
    transport   text NOT NULL DEFAULT 'stdio',
    command     text,
    args        jsonb,
    env         jsonb,
    cwd         text,
    url         text,
    enabled     boolean NOT NULL DEFAULT true,
    config      jsonb,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_mcp_servers_user ON mcp_servers(user_id);

CREATE TABLE workspaces (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title       text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_workspaces_user ON workspaces(user_id);

CREATE TABLE workspace_resources (
    id           uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    path         text NOT NULL,
    is_main      boolean NOT NULL DEFAULT false,
    position     integer NOT NULL DEFAULT 0
);
CREATE INDEX ix_workspace_resources_workspace ON workspace_resources(workspace_id);

CREATE TABLE compactions (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    session_id  uuid NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    range_start jsonb,
    summary     text,
    model       text,
    token_count integer,
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX ix_compactions_session ON compactions(session_id);

CREATE TABLE aux_model_prefs (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    task        text NOT NULL,
    model_route jsonb NOT NULL DEFAULT '{}'::jsonb,
    effort      text,
    updated_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, task)
);
CREATE INDEX ix_aux_model_prefs_user ON aux_model_prefs(user_id);

-- Session search: trigram FTS over message content.
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE INDEX ix_messages_content_trgm ON messages USING gin ((content::text) gin_trgm_ops);
