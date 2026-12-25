# Owned server port — swarm roadmap

Supersedes the roadmap in `owned-server-v0.md` (its schema/auth design detail remains
reference). Binding scope: `scope-2026-12-23-full-stack.md` as amended by
`scope-2026-12-24-open-source.md`. Process: deterministic-only merge bar
(`CLAUDE.md`, `_invariants.md`); no mandatory LLM review.

## Module structure (single crate `dokk-server`)

| Layer | Files | Owner |
|---|---|---|
| Composition root | `app.rs` (router + `AppState{stores: Arc<StoreSet>, jwt_secret}`), `main.rs`, `config.rs`, `lib.rs`, `error.rs`, all `mod.rs` | integrator (frozen) |
| Application | `auth/*`, `<domain>/{routes,types}.rs` | domain lane |
| Ports | `store/<domain>.rs` (async trait + records) | domain lane |
| Infrastructure | `infra/<domain>_pg.rs`, `infra/<domain>_mocks.rs`, `infra/<domain>_rows.rs` | domain lane |
| Contract | `docs/api/domains/<domain>.json` (vendor-cited) | domain lane |

Split is behavior-preserving (`check-refactor-preservation.py`). Domains scaffold
just-in-time per wave (`scaffold-domain.py`); no speculative stubs. Big domains split
routes to stay under the 400-line cap (chats 13 ops, knowledge 39 ops).

## Waves (mock-first → parallel coding; integrator ff-merges in dependency order)

| Wave | Lanes | Depends on | Milestone |
|---|---|---|---|
| **A** foundation | modular split + `StoreSet` + auth-complete (signup/signin/first-admin/browser-session/authorize-sets-user_id/middleware/keys-mounted/me/password) + dev setup + CI smoke | S3 | server runs locally; PKCE login completes |
| **B** chat loop | `chats` (CRUD+DAG), `models`, `folders`, `pins`, `tags` → then `providers`+`completions` (serial tail) | A | **working conversation** (`dokk --server … ask`) |
| **C** realtime+resources | `realtime` (socketioxide), `files`, `prompts`, `tools`/mcp, `connections`, `configs`, `groups`, `users`/admin | A; realtime after completions | streaming + resource parity |
| **D** knowledge | `knowledge`+`retrieval` (pgvector 384-dim) | files (C) | RAG/KB |
| **E** ops+cutover | staging/cutover (systemd, env 0600, operator OK); backup/restore drill | D | self-host cutover |

Web (SvelteKit + tokens) and the owned server are landed. Wave E remaining work is ops and cutover.

Critical path: **A → chats → completions**. Coupling seams: completions takes
`Arc<dyn ChatStore>` (persist) + `Arc<dyn RealtimeHandle>` (broadcast trait owned by the
realtime lane, not the socketioxide impl); knowledge takes `Arc<dyn FileStore>`.

## Lane → owned files (disjoint)

| Lane | Files |
|---|---|
| auth | `store/{users,credentials,sessions,api_keys}.rs`, `infra/auth_*.rs`, `auth/*`, `users/*` |
| chats | `store/{chats,messages}.rs`, `infra/chats_*.rs`, `chats/*` |
| completions | `completions/*` (routes, agentic, sse, `providers/{trait,openai,ollama}.rs`) |
| models / folders / pins / tags / prompts / tools / connections / configs | `store/<d>.rs`, `infra/<d>_*.rs`, `<d>/*` |
| files | `store/files.rs`, `infra/files_*.rs`, `files/*` (routes, extract) |
| knowledge | `store/{knowledge,knowledge_chunks}.rs`, `infra/knowledge_*.rs`, `knowledge/*` (routes, retrieval) |
| realtime | `realtime/*` (socketioxide mount, handlers, `RealtimeHandle`) |
| groups | `store/{groups,access_grants}.rs`, `infra/groups_*.rs`, `groups/*` |

## Deterministic test strategy (the merge bar — replaces LLM review)

Every lane ships:
- mock-store unit tests (CRUD round-trip, missing→None, uniqueness)
- handler contract tests (`oneshot` vs `build_router`, status + shape vs the slice)
- **flow integration tests**: multi-step happy path + negatives (replay / expiry /
  authorization / ownership / cross-session theft)
- PG-gated store tests (`require_db!`)

`scripts/server-smoke.sh` + CI `server-smoke` job boot the binary against pgvector:
health, signup→signin→JWT, API-key auth, full PKCE exchange, refresh-replay rejection,
signup-disabled-after-first-admin. The PKCE `code_hash`/`user_id` bug class is caught by
the end-to-end exchange flow test, deterministically.

## Architecture decisions (operator-confirmed 2026-12-24)

1. Modular per-domain split now, gated by refactor-preservation.
2. `StoreSet` facade keeps `AppState` small as domains grow.
3. `socketioxide` for realtime (contract-faithful namespaces/rooms/CONNECT auth).
4. Provider connector: minimal `stream(req) -> Stream<Delta>` + model-list + error
   mapping; OpenAI-compatible + Ollama first. Shape finalized at completions kickoff.
5. Embeddings (Wave D): 384-dim pgvector column declared; local `fastembed`/ONNX
   (one-command setup) vs Ollama pull — decide at knowledge kickoff, leaning fastembed.

## Known limitations

- Signup-disabled persists in `ConfigStore` (`get_signup_enabled` on boot).
  The in-process `AtomicBool` is the live flag after that load.
- First-admin bootstrap is insert-then-count==1 (vendor parity); concurrent first
  signups could both miss admin. Acceptable for single-operator setup; harden later.

## Deferred backlog (not v1)

memories, channels, notifications, tasks, teams, search, comments, notes, canvases,
artifacts, automations, images/audio/videos, evaluations, scim/saml, pipelines/functions
(Python — diverged; MCP instead).
