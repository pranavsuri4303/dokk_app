# compaction domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/compaction.json`](../api/domains/compaction.json).

Non-destructive compaction records for a session; raw history is never rewritten.

## Owns

- `crates/dokk-server/src/compaction/` — service, routes, DTOs, flow tests.
- `crates/dokk-server/src/store/compaction.rs`, `crates/dokk-server/src/infra/compaction_{pg,mocks,pg_tests}.rs`.
- `migrations/0006_capabilities.sql` table `compactions`; `docs/api/domains/compaction.json`.

## Endpoints

`POST /api/v1/sessions/{id}/compact` (202) · `GET /api/v1/sessions/{id}/compaction`.

## Behavior and current boundary

- Manual compaction reads the session's messages, derives the shadowed span (`range_start` = inclusive 0-based `{start, end}`) and a real token estimate, then summarizes via the configured model route; raw messages are never deleted or rewritten.
- `token_count` stores a chars/4 estimate over the rendered (role + content) text of the shadowed messages. `model` records the summarizer model id, or `null` when no summarizer is configured or the call fails (deterministic non-destructive fallback checkpoint).
- `compaction/summarizer.rs` resolves the `compaction` aux-model route, with catalog fallback, reusing `completions::providers::resolve_provider`. `compaction/history.rs::shadow_history` exists but the turn loop does not apply it to model-visible history yet.
- The request body (`range` / `retainTail`) is accepted but ignored; explicit range selection and automatic pressure triggers are pending.
- POST returns `202` with the committed status; GET returns the last committed record with status `succeeded` or `idle`. The manual path does not append a `CompactionEvent` to the session log.

## Seams

- `CompactionStore`, `MessageStore`, `ChatStore`; ownership is enforced before reads and writes. The `compaction` aux-model task is the summarizer route; provider resolution reuses `completions::providers::resolve_provider` and the `AuxModelService`.

## Gates

`cargo test -p dokk-server` · `make test-db` · `make check` · `make server-smoke`.

## Stop

- Never delete or rewrite raw messages (non-destructive invariant).
- Do not report a real token count until metering exists; keep placeholder semantics explicit.
