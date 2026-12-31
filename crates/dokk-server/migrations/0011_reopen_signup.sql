-- Re-open public signup after the first-admin bootstrap persisted false.
-- Runs once; a later admin disable stays in the config table.

INSERT INTO config (key, value, updated_at)
VALUES ('ui.enable_signup', 'true'::jsonb, now())
ON CONFLICT (key) DO UPDATE
SET value = EXCLUDED.value,
    updated_at = now();
