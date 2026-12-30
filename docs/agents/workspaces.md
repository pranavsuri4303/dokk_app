# workspaces domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/workspaces.json`](../api/domains/workspaces.json).

Workspace registry: project → environment → ordered directories, owner-scoped.

## Owns

- `crates/dokk-server/src/workspaces/` — service, routes, DTOs, flow tests.
- `crates/dokk-server/src/store/workspaces.rs`, `crates/dokk-server/src/infra/workspaces_{pg,mocks,pg_tests}.rs`.
- `migrations/0006_capabilities.sql` tables `workspaces`, `workspace_resources`; `docs/api/domains/workspaces.json`.

## Endpoints

`/api/v1/workspaces` (`GET`, `POST`) · `/{id}` (`GET`, `PATCH`, `DELETE`) · `/{id}/resources` (`PUT`) · `/{id}/sessions` (`GET`).

## Behavior and current boundary

- `POST /workspaces` creates or resolves by normalized main directory; the first workspace whose main directory matches is returned with `created: false`.
- Resources are replaced atomically with the main directory first; rename rejects blank titles and allows duplicates; delete is owner-scoped.
- Path spelling is validated only; filesystem `realpath`/directory checks belong to the Mac-local `dokk-local` lane.
- `GET /{id}/sessions` is wired but returns empty until a session↔workspace association exists.

## Seams

- `WorkspaceStore` port; `WorkspaceService` owns ownership checks; no server-side filesystem access.

## Gates

`cargo test -p dokk-server` · `make test-db` · `make check` · `make server-smoke`.

## Stop

- Do not add filesystem resolution on the server; keep it in `dokk-local`.
- Session membership needs a contract update before adding columns or associations.
