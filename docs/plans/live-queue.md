# Dokk live queue — 2027-01-02

Baseline: `main` [`40683fe`](https://github.com/pranavsuri4303/dokk_app/commit/40683feaac7ba2224ee011f88c78c853749e928a) · [v0.4.1](https://github.com/pranavsuri4303/dokk_app/releases/tag/v0.4.1) · [main CI passed](https://github.com/pranavsuri4303/dokk_app/actions/runs/53216641388).
Use this queue for dispatch, [coverage](../coverage.md) for layers, and the
[domain slices](../api/domains/) for fields. The numbered port-swarm batches are history.

## Landed — reuse

- **Web:** Appearance and Providers with hash navigation, ranked model picker,
  approvals, Files and Diff. See [preferences](../../web/src/lib/stores/preferences.svelte.ts),
  [picker](../../web/src/lib/components/molecules/ModelPickerContent.svelte) and
  [page wiring](../../web/src/routes/+page.svelte). [Tokens](../../design/tokens.json) are at `0.7.0`.
- **Server:** [mounted routes](../../crates/dokk-server/src/app_routes.rs) include MCP CRUD/lifecycle/discovery,
  workspace resources and session membership, hybrid session search, manual compaction,
  aux-model preferences, durable approvals and event replay. Execution stays server-side.
- **Native:** [session events](../agents/sessions.md) and [workspace files](../agents/workspace-files.md)
  already have SDK + flat FFI implementations; Files also has Apple views.

## Partial → next: U, web on existing APIs

| Parallel packet | Reuse → add |
|---|---|
| U-API-MCP | [MCP](../agents/mcp.md) → manage servers, inspect status/tools. No client execution or logging returned config. |
| U-API-WS | [Files list](../../web/src/lib/api/workspaceFilesApi.ts) already includes `sessionIds` → reuse for grouping; add [workspace creation and chat attachment](../api/domains/workspaces.json). |
| U-API-SEARCH | [Search](../api/domains/search.json) → `POST /api/v1/search/sessions` for ⌘K; `hasMore` is truncation, `complete` is index coverage. |
| U-API-COMP | [Compaction](../../crates/dokk-server/src/compaction/routes.rs) is GET status + POST compact, **not PUT**. [Aux models](../api/domains/aux-models.json) are GET + PUT per task. No compaction event writer yet. |

Then U-SET-SHELL (integrator owns page + hash wiring), U-MCP, U-WS, U-SEARCH,
U-COMP; optional U-EVENTS via `after_seq`. Verify P4, local demo, Playwright/axe,
screenshots + critique and `make web-check` before checkpoint.

## Open after U — checkpoint each wave

- **C · SDK → FFI:** [resources](../../crates/dokk-client/src/resources/mod.rs) and
  [FFI](../../crates/dokk-core/src/ffi/mod.rs) have MCP/search stubs; add workspaces,
  workspace-changes, compaction and aux-models. Wire tests first; [reserved names](../agents/_records.md)
  are not a field contract. Stop before CLI/Apple UI.
- **S · engines:** [completions](../../crates/dokk-server/src/completions/routes.rs) still use request history;
  apply [shadow history](../../crates/dokk-server/src/compaction/history.rs) without changing raw messages.
  [Summarization](../../crates/dokk-server/src/compaction/summarizer.rs) uses the aux route; titles do not.
  [MCP](../../crates/dokk-server/src/mcp/tools.rs) mounts lazily; isolate users, reconcile on boot and swap generations.
  [ACP](../../crates/dokk-server/src/acp/runtime.rs) is v2 only: fallback, cancel, reconnect/resume and edit containment remain.
  Modes are request-scoped; persistence and queued model options need contract review first.
- **F · local + UI:** [git browsing](../../crates/dokk-local/src/git/browser.rs) exists; [forge](../agents/forge.md)
  is contract-only (remotes, upstream/divergence, GitHub URLs, worktrees, FFI). Palette, phone polish and Apple parity later.
- **R · operator only:** [tailnet UI + API on :8443](../ops-runbook.md);
  [marker](../../crates/dokk-server/deployed-migration) `0010` vs [latest migration](../../crates/dokk-server/migrations/0011_reopen_signup.sql) `0011`.
  Verify the database journal before advancing the marker. No public cutover, tags or deploys.

Keep Dependabot separate. CUA, ACP installer, MCP-over-ACP and xterm stay deferred.
