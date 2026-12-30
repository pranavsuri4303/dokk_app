-- ACP connector + demo seed (Wave 3). Forward-only: adds the `acp` connection
-- kind and seeds offline demo models so `make demo` works with no external
-- providers or agent CLIs installed.

-- Relax the connections CHECK to accept the `acp` kind.
ALTER TABLE connections DROP CONSTRAINT connections_kind_check;
ALTER TABLE connections ADD CONSTRAINT connections_kind_check
    CHECK (kind IN ('openai', 'ollama', 'mcp', 'acp'));

-- Offline demo models (global: user_id NULL). The ACP model carries its local
-- command in meta.acp (command + literal args + display name).
INSERT INTO models (id, user_id, base_model_id, name, meta, params, is_active) VALUES
    ('demo-assistant', NULL, 'demo:assistant', 'Demo Assistant (offline)', '{}'::jsonb, '{}'::jsonb, true),
    ('demo-acp-agent', NULL, 'acp:demo', 'Demo ACP Agent', '{"acp": {"command": "node", "args": ["scripts/demo-acp-agent.mjs"], "display_name": "Demo ACP Agent"}}'::jsonb, '{}'::jsonb, true);
