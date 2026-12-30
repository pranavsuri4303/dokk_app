# workspaces domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/workspaces.json`](../api/domains/workspaces.json).

Workspace registry: project → environment → ordered directories, owner-scoped; a workspace also owns an ordered session account.

## Owns

- `crates/dokk-server/src/workspaces/` — service, routes, DTOs, flow tests (`flow_tests.rs`, `session_flow_tests.rs`, `session_http_tests.rs`, `mock_store_tests.rs`).
- `crates/dokk-server/src/store/workspaces.rs`, `crates/dokk-server/src/infra/workspaces_{pg,mocks,pg_tests}.rs`.
- `migrations/0006_capabilities.sql` tables `workspaces`, `workspace_resources`; `migrations/0009_workspace_sessions.sql` table `workspace_sessions`; `docs/api/domains/workspaces.json`.

## Endpoints

`/api/v1/workspaces` (`GET`, `POST`) · `/{id}` (`GET`, `PATCH`, `DELETE`) · `/{id}/resources` (`PUT`) · `/{id}/sessions` (`GET`) · `/{id}/sessions/{session_id}` (`PUT`, `DELETE`).

## Behavior and current boundary

- `POST /workspaces` creates or resolves by normalized main directory; the first workspace whose main directory matches is returned with `created: false`.
- Resources are replaced atomically with the main directory first; rename rejects blank titles and allows duplicates; delete is owner-scoped.
- Path spelling is validated only; filesystem `realpath`/directory checks belong to the Mac-local `dokk-local` lane.
- Session account: `PUT /{id}/sessions/{session_id}` prepends a chat owned by the caller to the workspace's account and returns its `SessionEnvironment`; re-attaching to the same workspace is a no-op, and a session accounted by another workspace → `409`. `DELETE` detaches idempotently and returns whether an association was removed. Both require an owned workspace and an owned session (missing/foreign → `404`); a real attach/detach advances the workspace `updatedAt`.
- `GET /{id}/sessions` and `Workspace.sessionIds` list accounted sessions newest-first, filtered to chats the caller still owns. `mainDirectory` is the workspace's main directory; `directories` are the other environment directories minus the main directory, anything inside it, and anything contained by another listed directory (lexical only; no filesystem checks on the server).
- Deleting a workspace or chat drops its `workspace_sessions` rows (`ON DELETE CASCADE`); the counterpart record is never deleted. Deleting a chat's association does not delete its history.
- `workspace_sessions` is a join table rather than a `chats` column so the session account stays owned by this domain (`UNIQUE (session_id)` = one workspace per session, `seq` = prepend order) and `store/chats.rs` / `ChatRecord` stay untouched.

## Seams

- `WorkspaceStore` port (+ `SessionAttachOutcome`); `WorkspaceService` owns ownership checks and reads `ChatStore` for session existence and `createdAt`; no server-side filesystem access.
- Routes ride the existing `workspaces::routes::router()` merge in `app_routes.rs`; no new wiring or `StoreSet` field is needed.

## Gates

`cargo test -p dokk-server` · `make test-db` · `make check` · `make server-smoke`.

## Stop

- Do not add filesystem resolution on the server; keep it in `dokk-local`.
- Session association is single-owner and contract-defined: update `docs/api/domains/workspaces.json` first before changing `workspace_sessions` semantics or adding ordering endpoints.
