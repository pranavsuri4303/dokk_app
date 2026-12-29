-- Wave 1 agentic core: append-only session event log + durable pending approvals.
-- Forward-only migration; never edit a landed file.

CREATE TABLE session_events (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    session_id  uuid NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    seq         bigint NOT NULL,
    kind        text NOT NULL,
    payload     jsonb NOT NULL DEFAULT '{}'::jsonb,
    created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX ix_session_events_session_seq ON session_events(session_id, seq);
CREATE INDEX ix_session_events_session_created ON session_events(session_id, created_at);

CREATE TABLE pending_approvals (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    session_id  uuid NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
    turn_id     uuid,
    call_id     text,
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    tool_name   text NOT NULL,
    subject     text,
    state_token text,
    status      text NOT NULL DEFAULT 'pending',
    decided_at  timestamptz,
    decided_by  uuid REFERENCES users(id) ON DELETE SET NULL,
    expires_at  timestamptz,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX ix_pending_approvals_user_status ON pending_approvals(user_id, status);
CREATE INDEX ix_pending_approvals_session ON pending_approvals(session_id);
