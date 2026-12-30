# workspace-changes domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/workspace-changes.json`](../api/domains/workspace-changes.json).

Read-only git changes/diff browser over a workspace's main root (S14): a porcelain status + numstat listing and a single-file unified diff, feeding the web Diff tab. Never mutates the repository.

## Owns

- `crates/dokk-server/src/workspace_changes/` — `confine.rs` (path/ref confinement), `git.rs` (read-only subprocess runner), `service.rs` (status/numstat/diff + porcelain parsing), `routes.rs`, `types.rs`, `errors.rs`, flow tests (`flow_tests.rs`), wire tests (`http_tests.rs`), `test_support.rs`.
- `docs/api/domains/workspace-changes.json`.
- No store port, no tables, no migrations: the domain reads `WorkspaceStore` and the git CLI directly.

## Endpoints

`GET /api/v1/workspaces/{id}/changes?base=&includeUntracked=` → `{git, root, branch?, head?, base?, files:[{path, status, staged, additions?, deletions?, binary}], truncated}` · `GET /api/v1/workspaces/{id}/changes/diff?path=&staged=&base=` → `{path, diff, binary, truncated}`.

## Behavior and current boundary

- **Read-only**: every git command is `git -C <root>` with explicit args via `tokio::process::Command` (never a shell, never a mutating command). Content is never logged.
- **Confinement**: the `diff` `path` rejects NUL (`bad-request`), absolute paths and `..` segments (`outside-workspace`), and a leading `-` (flag injection). `base` rejects NUL/whitespace/`..`/leading `-` and is verified with `rev-parse --verify <base>^{commit}`. Git-reported paths outside the main root are dropped.
- **Caps (fail closed)**: diff stdout caps at 2 MiB; the listing caps at 2000 files; each git command has a 10-second wall-clock timeout. `truncated` marks a cut; a timeout/git-unavailable maps to `downstream` (502).
- **Non-git root**: the listing returns `{git:false, root, files:[]}` (200); the diff returns `not-a-git-repo` (400). No data is faked.
- **Status mapping**: porcelain XY pairs map to `added`/`modified`/`deleted`/`renamed`/`copied`/`untracked`/`conflicted`; `staged` is true when the index side is non-empty. `additions`/`deletions` come from `git diff --numstat HEAD` and are omitted for untracked/binary files.
- **Error mapping** (stable `<code>: <message>` prefix on the existing `ServerError` envelope): `not-found` → 404, `outside-workspace` → 403, `bad-request`/`not-a-git-repo` → 400. A foreign or missing workspace returns 404 without leaking existence.

## Seams

- Reads `WorkspaceStore::get(id, user_id)` for ownership; otherwise touches no store port and no `StoreSet` field. Routes ride the existing `workspace_changes::routes::router()` merge in `app_routes.rs`; no new wiring.

## Gates

`cargo test -p dokk-server` · `cargo clippy -p dokk-server --all-targets -- -D warnings` · `make check` · `make server-smoke`.

## Stop

- No git writes; keep the browser read-only and confined to the workspace's main root.
- No new tables, migrations, or dependencies.
- Error codes and response shapes are contract-defined: update `docs/api/domains/workspace-changes.json` first before changing semantics.
