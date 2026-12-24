# Owned server v0 — architecture and execution plan

Status: **draft for operator approval** (2026-12-24). Authority:
`docs/plans/scope-2026-12-24-open-source.md` (Step 3 go given in session;
frozen-file diffs still need per-batch explicit OK with printed diff).
Domain reference: `docs/architecture.md`; vendor model inventory:
`vendor/open-webui` @ `dd63cdd5` (behavioral reference, never shipped).

## Crate layout

| Crate | Role | Notes |
|---|---|---|
| `dokk-domain` (new) | pure domain: DAG chats (`History`, `ChatDoc`, `RawMessage`, `flatten_thread`), realtime `{envelope,events}` shapes, timestamp-unit helpers | extracted from `dokk-owui` (A3); WASM-clean; `dokk-owui` re-exports preserve its public API (Phase R split pattern) |
| `dokk-server` (new) | bin `dokk-server` + lib; the owned server | axum 0.8, sqlx 0.9 (postgres), pgvector 0.4, socketioxide 0.19, jsonwebtoken 12, argon2 0.6 / bcrypt 0.19 (versions verified on crates.io 2026-12-24) |

- `dokk-owui` → `dokk-domain`; `dokk-core`/`dokk-cli` unchanged.
  `RealtimeTransport`/`rt_trait` stays client-side (the seam clients
  extend); the server runs its own realtime.
- **The server never imports `dokk-owui`.** Internal-API wire types are
  owned by the server, scaffolded from the versioned contract slices
  (`scripts/scaffold-domain.py` pattern); client and server each implement
  the contract, as any client/server pair does.
- Layers mirror Phase R: domain (dokk-domain) ← application (use-cases,
  store ports) ← infrastructure (axum, sqlx adapters, socket.io,
  provider connectors). Composition root: `main.rs` only.

## Storage — Postgres + pgvector, Supabase-connectable

- sqlx postgres; migrations = SQL files via `sqlx::migrate!`
  (`crates/dokk-server/migrations/`). Fresh schema, no OWUI migration.
- **Store ports**: per-aggregate repository traits in application
  (`UserStore`, `ChatStore`, `ModelStore`, `SessionStore`, `FileStore`,
  `KnowledgeStore`, `PromptStore`, `ToolStore`, …); Postgres adapters in
  infrastructure. Supabase Cloud / Neon / RDS / local container =
  connection string only (amendment decision 4).
- **Normalized DAG** — vendor precedent: v0.14.3 already stores messages
  as rows (`chat_message`, `models/chat_messages.py:272-319`) with `parent_id`
  and read-time `childrenIds` reconstruction (`:586-614`); `chat.chat`
  JSON holds config only. Dokk keeps the separation and fixes the
  baggage: real FKs (OWUI has almost none), uuid PKs instead of composite
  `{chat_id}-{message_id}`, `childrenIds` derived from `parent_id` and
  never stored, `timestamptz` instead of the s/ms/ns mix with read-time
  `>10^10` normalization (`models/chat_messages.py:43-61`). The wire layer
  assembles the UUID-keyed `history.messages` map; wire shape stays
  contract v1.
- **`timestamptz` everywhere in the DB.** Unit conversion lives at the
  wire edge (message SECONDS / chat MILLISECONDS per contract v1; pins
  get explicit pin/unpin routes and drop nanoseconds — recorded in
  `docs/upstream-candidates.md` as server-side fixes).
- uuid v7 PKs (time-ordered; wire remains uuid strings).
- **Multi-user from day one**: `user_id` ownership on all aggregates,
  `groups` + `access_control` jsonb (OWUI semantics); RLS optional later.
- Embeddings: `knowledge_chunks.embedding vector(384)`
  (`BAAI/bge-small-en-v1.5`), `CREATE EXTENSION vector` in migration 0001.

## Schema 0001 (refined against vendor model inventory, 2026-12-24)

All timestamps `timestamptz`; all `user_id` columns real FKs with
deliberate ON DELETE behavior; uuid v7 PKs unless noted.

| Table | Key columns / semantics | Vendor reference |
|---|---|---|
| `users` | id, email unique, name, role (admin/user/pending), profile_image_url (real URL/file ref, not a route pattern), settings jsonb, archived_at | models/users.py:150-188 |
| `credentials` | user_id PK/FK, password_hash (argon2id new; verify bcrypt+argon2), mfa jsonb, version int (replaces `session_stamp` CAS) | models/auths.py:27-37, 278-295 |
| `api_keys` | id, user_id FK, key_hash (sha256), hint, name, expires_at, last_used_at, revoked_at — **multiple named keys per user** (OWUI: one, replace-on-insert) | models/users.py:254-264, 961 |
| `sessions` | id, user_id nullable (pending PKCE), token_hash, refresh_token_hash, data jsonb, expires_at + idle timeout | auth_sessions.py:11-44 |
| `chats` | id, user_id FK, title, chat jsonb (config only: models/params/options), current_message_id, folder_id FK, share_id uuid UNIQUE, archived_at, meta jsonb (unstructured only) | models/chats.py:195-248 — share_id is a unique share token, not an FK; the FK is shared_chats.chat_id → chats |
| `messages` | id uuid PK, chat_id FK cascade, user_id FK, parent_id, role, content jsonb (string-or-blocks OR-shape kept for wire v1), output/model_id/files/sources/meta/usage/error/status_history, done | models/chat_messages.py:272-319; childrenIds derived at read |
| `models` | id text PK, user_id FK, base_model_id, name, meta/params/info jsonb, is_active — workspace models = subagents (rule 5) | models.py |
| `folders` | id, user_id FK, parent_id, name, is_expanded — queried meta fields become columns | models/folders.py:20-33 |
| `tags` | id uuid PK, user_id FK, name, unique(user_id, name) — replaces name-derived id + composite PK | tags.py:34-84 |
| `resource_tags` | polymorphic join, CHECK(resource_type), indexed | tags.py:50-63 |
| `resource_pins` | user_id, resource_type (**incl. chat**), resource_id, pinned_at, ordinal — one pin mechanism, explicit pin/unpin routes (replaces toggle-only bool + ns timestamps) | models/pins.py:60, models/chats.py:1577 |
| `groups` / `group_members` | hierarchical groups, permissions jsonb (teams deferred) | models/groups.py:36-90 |
| `access_grants` | resource_type × principal_type (user/group/anyone) × permission (read/write), CHECK + indexes; native from day one, no access_control-JSON bridge | access_grants.py:24-100 |
| `files` | id, user_id FK, hash, filename, path, content_status, meta jsonb — extracted content OUT of the row (OWUI `file.data` blob + `defer()` problem) | models/files.py:18-31 |
| `knowledge` | id, user_id FK, name, description, meta jsonb | models/knowledge.py:49-62 |
| `knowledge_files` | knowledge_id/file_id join + directory_id | models/knowledge.py:100-116 |
| `knowledge_directories` | hierarchical, unique(knowledge_id, parent_id, name) — oikb directory endpoints need this | models/knowledge.py:64-80 |
| `knowledge_chunks` | file_id, knowledge_id, chunk_index, content, embedding vector(384) | Chroma replacement |
| `prompts` / `prompt_history` | command unique per user, content, version_id → history (prompt library with versioning) | models/prompts.py:41-57 |
| `tool_servers` | id, user_id FK, name, url, config jsonb — mcpo-compatible connections (interop first). Python tools/functions are NOT ported; MCP-native instead (recorded divergence) | tools.py, config tool_server.connections |
| `connections` | id, user_id FK, kind (openai/ollama/mcp), url, key_hash, config jsonb — providers + connectors | direct_connections |
| `chat_files` | chat↔file join (+ optional message_id) | models/chats.py:283-297 |
| `shared_chats` | share token PK, snapshot jsonb, share_mode **column** (not buried in blob) | shared_chats.py:24-36 |
| `config` | global key-value settings | config.py |

Later waves (not 0001, P7): memories, notes, channels/messages/reactions,
feedbacks, automations, tasks, teams, comments, notifications, `devices`
(device pairing — amendment decision 8).

## Auth (rule 2)

- Verify **bcrypt and argon2** hashes (vendor `utils/auth.py:200-221`
  semantics); new hashes argon2id. Unknown email still verifies against
  a placeholder hash (CWE-208 timing mitigation, `models/auths.py:368-388`).
- PKCE native sessions, OWUI-shaped `/api/v1/auths/sessions/*`
  (request → loopback callback → tokens); access JWT **15 min**,
  refresh rotation + revocation via `sessions`; `credentials.version`
  replaces OWUI's `session_stamp` CAS.
- `sk-` keys REST-only — never accepted on the socket.io transport.
  SHA-256 hashed at rest (vendor precedent, `models/users.py:255,464`); Dokk
  adds multiple named keys + individual revocation + show-once.
- Secrets: env file mode 0600 on the server; zero secrets in git (R9).

## Realtime (rule 3 transport)

- socketioxide 0.19 as an axum layer at `/ws/socket.io`; CONNECT auth
  `{"token": <session token>}`; `events:chat` join/leave; **sid is the
  `session_id`** — real-or-omitted, never fabricated. Payload shapes
  mirror what `check-realtime.py` asserts client-side; server wire tests
  assert the same shapes from the server side.

## Completions loop (rules 3/5 — server-side)

- `POST /api/chat/completions`: `chat_id`/`id`/`stream:true` quad; new
  chat = `parent_id:null`, `chat_id` omitted → server assigns + persists.
- Agentic loop runs here: provider connectors (OpenAI-compatible incl.
  the Aliyun endpoint, Ollama), MCP tool servers via `tool_servers`, RAG
  over `knowledge_chunks`, subagents = workspace model ids.
- **UC-9 root fix**: REST SSE streams real deltas (no silent empty);
  socket.io stays the primary native-client path until clients update.

## oikb surface (required integration)

`POST /api/v1/knowledge/{id}/sync/diff` (vendor `routers/knowledge.py:2016`),
`/sync/cleanup` (`:2147`), `POST /api/v1/files/` with `knowledge_id` +
`file_hash` metadata, directory create + KB file list. Stock oikb syncs
unchanged; its license recorded when shipped (`docs/legal.md`).

## Contract discipline

Internal API = versioned per-domain slices (`docs/api/domains/`);
`x-source` cites vendor for inherited behavior and owned-server source
for new behavior; `make contract` aggregate; wire-shape tests both sides
(R4); nothing undocumented exists (rule 4 discipline, now citing our
server). Evolution per amendment decision 5 — efficiency fixes land as
versioned slice changes, never invented fields.

## Increments (merge-train order, one at a time)

1. **S1 `refactor/domain-extract`** — `dokk-domain` crate; move
   `chats.rs` + `realtime/{envelope,events}` with re-exports; checker map
   + baselines; behavior identical, gates green.
2. **S2 `feat/server-scaffolding`** — `dokk-server` skeleton: config,
   axum app factory, `/health`, sqlx pool + migration runner, 0001 schema,
   `UserStore`/`ChatStore` ports + adapters, wire tests with mock stores;
   CI postgres service container.
3. **S3 `feat/server-auth`** — passwords, PKCE sessions, api keys, JWT.
4. **S4 `feat/server-completions`** — provider connectors, SSE +
   persistence, UC-9 fix.
5. **S5 `feat/server-realtime`** — socketioxide, `events:chat`, sid.
6. **S6 `feat/server-resources`** — models/folders/pins/tags/knowledge/
   files/prompts/tools + oikb surface.
7. **S7 `ops/staging`** — systemd unit in-repo, bind `127.0.0.1:18080`,
   env 0600, client live verify → operator cutover OK (test instance
   stops; adjacent services untouched).

Web app (scope step 5) starts after TD-9 spike verdicts are approved.
TD-8 naming lanes schedule alongside; new crates are Dokk-native from
commit one.

## Frozen-file batch (explicit OK + printed diff before landing)

- Workspace `Cargo.toml`: new members (server deps stay crate-local per
  existing policy); `Cargo.lock` regenerated.
- `scripts/check-module-deps.py`: `CRATE_RULES` + `LAYERS` for
  `dokk-domain`/`dokk-server`.
- `dokk-owui` `lib.rs` wiring + re-exports (S1).
- `.github/workflows/ci.yml`: postgres service for server DB tests (S2).
- Baselines: file-length/comment-density `--update-baseline` after S1.
  **Flag:** moved files count as new to the comment-density ratchet
  (≤0.30); `chats.rs` may need a TD-1 trim during the move.
- `Makefile`: server run/test targets (S2, optional).

## Gate impact

- New crates: workspace lints (pedantic `-D warnings`, `unsafe_code`
  deny) + `#![forbid(unsafe_code)]` at `dokk-server` root.
- WASM gate: `dokk-domain` must pass `wasm32-unknown-unknown` (pure
  types); `dokk-server` is native-only, outside the WASM gate.
- Server wire-shape coverage joins `check-wire-coverage.py` scope in S2
  (same frozen batch).
