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

- Manual compaction reads the session's messages, writes a deterministic placeholder summary, and persists a record; raw messages are never deleted or rewritten.
- `token_count` currently stores the raw message count as a placeholder; the request body (`range` / `retain_tail`) is accepted for wire shape but ignored.
- GET returns the last committed record with status `succeeded` or `idle`.
- Not yet implemented: model-summarizer call, range derivation, shadow-replacement history derivation, and real token metering.

## Seams

- `CompactionStore`, `MessageStore`, `ChatStore`; ownership is enforced before reads and writes. The `compaction` aux-model task is the intended summarizer route.

## Gates

`cargo test -p dokk-server` · `make test-db` · `make check` · `make server-smoke`.

## Stop

- Never delete or rewrite raw messages (non-destructive invariant).
- Do not report a real token count until metering exists; keep placeholder semantics explicit.
