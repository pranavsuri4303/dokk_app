# search domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/search.json`](../api/domains/search.json).

Server-side session search over persisted messages.

## Owns

- `crates/dokk-server/src/search/` — service, `rank.rs` (hybrid merge + cosine/semantic score), routes, DTOs, flow + semantic tests.
- `crates/dokk-server/src/store/search.rs` (`SearchHit`, `MessageToEmbed`, `NewMessageEmbedding`, `SessionSearchStore`), `crates/dokk-server/src/infra/search_{pg,mocks,mocks_tests,pg_tests}.rs`.
- `migrations/0006_capabilities.sql` trigram index `ix_messages_content_trgm`; `migrations/0008_search_semantic.sql` table `message_embeddings` (`vector(384)`); `docs/api/domains/search.json`.

## Endpoints

`POST /api/v1/search/sessions`.

## Behavior and current boundary

- Hybrid: trigram-accelerated `ILIKE` lexical hits plus pgvector semantic hits (`message_embeddings`, 384-dim cosine normalized to `[0, 1]`) merged into one best-first list, at most one hit per session; equal scores keep input order and prefer the lexical hit (it carries highlights). `has_more` reports truncation.
- Semantic retrieval is additive and best-effort: the query is embedded through the `Embedder` port (`OllamaEmbedder`, `DOKK_EMBEDDING_URL`/`DOKK_EMBEDDING_MODEL`, default `all-minilm`); up to 50 unembedded messages are backfilled per search; if embedding fails the search still returns lexical hits. `complete`/`progress` report embedding coverage (`indexed`/`total`; O(n) count per query — revisit when the index grows).
- Accepts contract fields `title`, `prompt`, `response`, `thinking`, `tool-call`, `tool-result`; the lexical index produces `prompt`, `response`, `tool-result`. A `fields` filter keeps the search purely lexical (a field list never admits `semantic`). Blank/NUL queries, out-of-range limits (1..=100), and unknown or empty fields are 400s.
- Scope `session` filters one session; `workspaces` scope keeps only sessions accounted to the caller-owned workspace ids (`workspace_sessions`); an empty list matches no session, and foreign/unknown workspace ids are ignored (never leak another user's sessions). A workspace with no accounted sessions yields an empty result.

## Seams

- `SessionSearchStore` port; reads the live `messages` table plus `message_embeddings` (`unembedded_messages`, `index_embeddings`, `embedding_coverage`, `search_semantic`); scoring weights and role→kind mapping live beside the store port (`store/search.rs`), merge/rank in `search/rank.rs`. `SearchService::with_workspaces` attaches the `WorkspaceStore` used to resolve `workspaces` scope.

## Gates

`cargo test -p dokk-server` · `make test-db` · `make check` · `make server-smoke`.

## Stop

- Never return hits from sessions the caller does not own.
- Semantic results must come from a real embedding path (`message_embeddings` + `Embedder`); never fake `kind: "semantic"` or return hits for unowned sessions.
