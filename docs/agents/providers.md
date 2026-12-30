# providers domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/connections.json`](../api/domains/connections.json).

Model-agnostic, per-user provider connections (Open WebUI-style): each user stores
their own provider connectors with recoverable, encrypted credentials, and the
completion loop resolves a provider per user at request time.

## Owns

- `crates/dokk-server/src/connections/` — `crypto.rs` (AES-256-GCM), `routes.rs`
  (CRUD), `discovery.rs` (model listing), `provider.rs` (resolution), `types.rs`.
- `crates/dokk-server/src/store/connections.rs`, `crates/dokk-server/src/infra/connections_{pg,mocks}.rs`.
- `migrations/0010_connection_secrets.sql` (adds `key_ciphertext`, `key_hint`).
- `docs/api/domains/connections.json`.

## Key handling

- Keys are write-only: `POST`/update accept `key`, but responses expose only
  `has_key` and a masked `key_hint` (`••••<last 4>`); the key, hash, and
  ciphertext are never returned or logged.
- At rest a key is `v1:<base64(nonce||ct||tag)>` AES-256-GCM (ring), 96-bit random
  nonce, AAD `dokk:connection:<id>` (stable across url edits), key
  `DOKK_ENCRYPTION_KEY` (base64 of 32 bytes, read via `config::encryption_key()`).
- A SHA-256 `key_hash` is retained for Open WebUI wire compatibility.
- Missing/invalid `DOKK_ENCRYPTION_KEY` when a key is supplied → clear error,
  never plaintext. `key: ""` clears; update `key: None` keeps the existing key.
- A keyless connection is valid: discovery and resolution call the upstream
  without an `Authorization` header (`crypto::optional_connection_key`), and
  `OpenAiProvider` attaches the bearer token only when a key is non-empty.

## Endpoints

`GET/POST /api/v1/connections` · `GET/DELETE /api/v1/connections/{id}` ·
`POST /api/v1/connections/{id}/update` · `GET /api/v1/connections/{id}/models`
(discovery: openai `{url}/models`, ollama `{url}/api/tags`, mcp/acp → 400).

## Resolution rules

`connections::provider::resolve_for_user(state, user_id, model) -> ResolvedProvider
{ provider, model }` selects the upstream model id (`model`) and provider:

- `base_model_id` `demo:` → `DemoProvider`; `acp:` → rejected (ACP backend owns it).
- `ollama:` → the user's first `ollama` connection URL, else global `ollama_provider`;
  upstream model = suffix.
- Otherwise OpenAI-compatible, in order: `model.meta.connection_id` (owned row) →
  `base_model_id` prefix matching a connection `config.prefix` (upstream = suffix) →
  the user's single `openai` connection → global `openai_provider` (env fallback).
  Multiple `openai` connections with no `connection_id`/prefix → 400 ambiguous.
  Non-prefixed upstream model = `model.id`.

## Seams

- `ConnectionStore` (list + owned get) + `AppState::{openai_provider, ollama_provider}`.
- `crypto::decrypt_connection_key` is shared by discovery and resolution.
- `completions/routes.rs` calls `resolve_for_user` and streams with the returned
  `provider` + upstream `model` (the only call site that picks per-user credentials;
  `compaction/summarizer.rs` keeps the global `resolve_provider`).

## Gates

`cargo test -p dokk-server` · `make test-db` · `make check`.

## Stop

- Do not edit `auth/**`; the `completions/routes.rs` seam is the single `resolve_for_user` call (keep it there).
- Never add a key/ciphertext to a response, error, or log (R9).
