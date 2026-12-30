# search domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/search.json`](../api/domains/search.json).

Server-side session search over persisted messages.

## Owns

- `crates/dokk-server/src/search/` — service, routes, DTOs, flow tests.
- `crates/dokk-server/src/store/search.rs`, `crates/dokk-server/src/infra/search_{pg,mocks,pg_tests}.rs`.
- `migrations/0006_capabilities.sql` trigram index `ix_messages_content_trgm`; `docs/api/domains/search.json`.

## Endpoints

`POST /api/v1/search/sessions`.

## Behavior and current boundary

- Lexical v1: trigram-accelerated `ILIKE` over `messages.content`; one hit per session, best-first, bounded excerpts, `has_more`, and `complete` for live-table coverage.
- Accepts contract fields `title`, `prompt`, `response`, `thinking`, `tool-call`, `tool-result`; v1 indexes `prompt`, `response`, `tool-result`. Blank/NUL queries, out-of-range limits, and unknown or empty fields are 400s.
- Scope `session` filters one session; `workspaces` scope returns an empty result because no session↔workspace association exists yet.
- Not yet implemented: pgvector semantic hits (`kind: "semantic"`).

## Seams

- `SessionSearchStore` port; reads the live `messages` table; scoring weights and role→kind mapping live beside the store port.

## Gates

`cargo test -p dokk-server` · `make test-db` · `make check` · `make server-smoke`.

## Stop

- Never return hits from sessions the caller does not own.
- Semantic results require a contract update and a real embedding path; do not fake `kind: "semantic"`.
