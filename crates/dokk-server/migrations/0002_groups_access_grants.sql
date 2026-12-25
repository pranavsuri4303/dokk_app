-- Migration 0002: Wave C groups lane (integrator-numbered from lane DDL).
-- Expand-only: groups gains data/meta (share + default_models config);
-- access_grants.resource_id widens to text (group/team ids are not uuids)
-- and the resource_type CHECK admits 'folder'; group_members gains a
-- unique (group_id, user_id) so membership is a set, not a multiset.

ALTER TABLE groups ADD COLUMN data jsonb;
ALTER TABLE groups ADD COLUMN meta jsonb;

ALTER TABLE access_grants ALTER COLUMN resource_id TYPE text USING resource_id::text;
ALTER TABLE access_grants DROP CONSTRAINT access_grants_resource_type_check;
ALTER TABLE access_grants ADD CONSTRAINT access_grants_resource_type_check
    CHECK (resource_type IN ('knowledge', 'model', 'prompt', 'tool', 'note', 'channel', 'file', 'folder'));

ALTER TABLE group_members ADD CONSTRAINT ux_group_members_group_user UNIQUE (group_id, user_id);
