-- Workspace session account: which workspace accounts each session.
-- A session is accounted by at most one workspace; deleting either record drops
-- the association without touching the other record or its history.
-- Forward-only; never edit landed migrations.

CREATE TABLE workspace_sessions (
    seq          bigserial PRIMARY KEY,
    workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    session_id   uuid NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    UNIQUE (session_id)
);
CREATE INDEX ix_workspace_sessions_workspace ON workspace_sessions(workspace_id);
