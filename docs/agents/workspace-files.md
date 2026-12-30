# workspace-files domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/workspace-files.json`](../api/domains/workspace-files.json).

Read-only filesystem browser over a workspace's ordered roots (main directory first): listing, stat, paged text, raw bytes, and bounded search. Never mutates the filesystem.

## Owns

- `crates/dokk-server/src/workspace_files/` — `confine.rs` (path confinement), `service.rs`, `routes.rs`, `types.rs`, `errors.rs`, flow tests (`flow_tests.rs`), wire tests (`http_tests.rs`).
- `docs/api/domains/workspace-files.json`.
- Apple seam (A-FILES): `crates/dokk-client/src/resources/workspace-files.rs` (client resource + wire tests), `crates/dokk-core/src/ffi/workspace_files.rs` (flat `DokkWorkspace*` records + `DokkController` methods), `apple/Shared/Features/Files/**` (read-only `WorkspaceFilesView` / `FilePreviewView`).
- No store port, no tables, no migrations: the domain reads `WorkspaceStore` and the filesystem directly.

## Endpoints

`GET /api/v1/workspaces/{id}/files` · `GET /api/v1/workspaces/{id}/file/stat` · `GET /api/v1/workspaces/{id}/file/text` · `GET /api/v1/workspaces/{id}/file/raw` · `POST /api/v1/workspaces/{id}/files/search`.

## Behavior and current boundary

- **Read-only**: no write/rename/delete; content is never logged. Roots are the workspace's ordered resources (main first, by `position`), canonicalized on disk; relative `path` resolves against the main root and an absolute `path` must canonicalize inside one of the roots.
- **Confinement**: NUL is `bad-request`; any `..` segment, an absolute path outside the roots, and a symlink escape are `outside-workspace` (403). A final symlink on a file/stat read is rejected even when it points inside; a directory symlink is followed only when its resolved target stays inside a root. Listing/search never follow symlinks.
- **Caps (fail closed)**: listing caps at 2000 entries (`truncated: true`); text is 1-based `offset`/`limit` (default/max 5000 lines, 2 MiB per page), `eof` true only when the last line is reached, offset past end → empty text; files over 32 MiB are `too-large`; raw is a 0-based byte window (default/max 2 MiB) with `Content-Type: application/octet-stream` + `Content-Length`, a window past EOF returns fewer/zero bytes. Search is bounded (500 dirs / 5000 files / 200 matches) and never follows symlinks.
- **Error mapping** (stable `<code>: <message>` prefix on the existing `ServerError` envelope): `not-found` → 404, `outside-workspace` → 403, `bad-request`/`too-large`/`not-text`/`not-regular-file`/`not-directory` → 400. A foreign or missing workspace returns 404 without leaking existence.
- **Ignore handling**: `.git`, `node_modules`, `dist`, `build`, `target`, `.next` are skipped by default. `respectIgnore`/`respectGitignore` are best-effort (no gitignore parser), so requesting one sets `incomplete: true`.

## Seams

- Reads `WorkspaceStore::get(id, user_id)` for ownership; otherwise touches no store port and no `StoreSet` field. Routes ride the existing `workspace_files::routes::router()` merge in `app_routes.rs`; no new wiring.

## Gates

`cargo test -p dokk-server` · `cargo clippy -p dokk-server --all-targets -- -D warnings` · `make check` · `make server-smoke`.

## Stop

- No filesystem writes; keep the browser read-only and confined to the workspace roots.
- No new tables, migrations, or dependencies; gitignore support stays best-effort until an `ignore` crate is approved.
- Error codes and response shapes are contract-defined: update `docs/api/domains/workspace-files.json` first before changing semantics.
