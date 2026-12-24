# Scope decision — 2026-12-23: personal-use full stack

Status: **approved by the user 2026-12-23**; merged. **Amended 2026-12-24**
by `docs/plans/scope-2026-12-24-open-source.md` (open source/MIT, disposable
test data, Postgres + pgvector with Supabase connectability, contract
evolution, Dokk-native naming, unified design system). Where the two
conflict, the amendment wins. Original record follows.

Supersedes, once merged:

- Path A “thin client; never rebuild the server” (`CLAUDE.md`)
- `docs/plans/scope-2026-12-23-native-everywhere.md` as the *current*
  execution authority (native-everywhere remains a later platform goal,
  not the next build)
- The thin-client reading of `docs/plans/full-client-port.md` (coverage
  waves survive as owned-server features after Phase R)

Inventory source of truth: `docs/infra-inventory.md` (live 2026-12-23).
Legal record: `docs/legal.md`.

## Product

Dokk becomes a **personal-use, fully owned stack**:

- Rust server core owns auth, persistence, completions loop, RAG,
  knowledge, files, settings
- SQLite database owned by Dokk (schema may start from migrated OWUI
  semantics, then diverge)
- Own web app
- Existing macOS/iOS apps, Rust client core, and `dokk` CLI stay
  first-class clients
- Open WebUI v0.14.3 (`vendor/open-webui` @ `dd63cdd5`) is the
  **behavioral reference and migration source**

The operator’s 2026-12-23 evening directive: personal research use;
copying from Open WebUI and other OSS is allowed where it saves time;
oikb integration is required. Server execution stays server-side (no
client-side agent loop). Vendor Python is never shipped as the Dokk
server and `vendor/` stays unmodified.

## What still serves from the old plan

- Five API contract rules, now the **internal client ↔ owned-server**
  contract (DAG chats, split auth, server-side agentic loop, no invented
  fields, workspace-model subagents)
- Design tokens (`design/tokens.json` → Swift + CSS)
- Deterministic gates, comment-density ratchet, secret scan, citation
  checks, wire-shape tests
- Agent packs, merge-train, conventional commits, worktree lanes
- Rust client / UniFFI / SwiftUI / CLI
- P1–P7, with P5 updated: we own the server, so “upgradeable” means
  migration + our contract, not tracking OWUI releases
- P6: `docs/upstream-candidates.md` becomes the **server fix-it backlog**

## Execution order (approvals)

0. Inventory — done in `docs/infra-inventory.md`
1. This scope + `docs/legal.md` — **user approves, then merge**
2. Phase R architecture refactor — gates first; frozen-file edits need
   explicit approval; no behavior change
3. Owned Rust server
4. Staging on a **copy** of live data; user-approved cutover
5. Web app parity (login, model picker, streaming chat), then divergence
6. Fix-it backlog + coverage waves via the scaffolder

Never skip: scope merge, frozen-file approval, cutover confirmation,
decommission confirmation.

## Phase R — file-length caps (proposed)

Ratchet, same pattern as comment density: committed per-file baseline;
existing files may not grow; `--update-baseline` lowers caps as splits
land; **new** files are hard-capped.

| Kind | New-file cap | Why |
|---|---|---|
| Rust production module | **400** lines | Current monsters are 1–2k. 400 is a screenful-plus of focused logic; tests live in separate files so the cap measures the module, not the suite |
| Rust test / fixture module | **500** lines | Table-driven wire tests run long; still bounded |
| SwiftUI view / atom / molecule / organism | **200** lines | `ChatStreamView` is 343 today; 200 forces extraction of atoms |
| Swift view model | **300** lines | `ChatStreamModel` is 505; 300 keeps models thin and fake-testable |
| Swift other (bridge, parsers) | **300** lines | Bridge is 275; leave a little headroom without allowing a new monolith |
| Generated (`DokkTheme`, UniFFI bindings, contract aggregate) | exempt | Already generated; other gates own them |

Grandfather: files over the new-file cap stay at their measured baseline
until a split commit lowers them. A new file that needs more than the cap
is a split, not an exception.

Also land before any split:

- module-dependency checker (layers below)
- UI atomicity check (one public component type per Swift view file;
  tokens-only styling already grepped in CI)
- domain scaffolder: contract slice → client module + tests → FFI records
  → CLI subcommand → UI stubs

Existing gates stay: fmt, clippy `-D warnings`, tests, tokens, contract,
secrets, citations, wire coverage, comment density, realtime greps,
swift-lint, shell-check.

## Phase R — layers and seams

Dependency rule: inner layers never import outer. UI never sees wire
types (P2). One reason to change per module. Dependencies injected
through seams. Composition roots only: CLI `main`, FFI init, Swift `@main`,
server `main`.

| Layer | Owns | Examples today |
|---|---|---|
| Domain | entities, value types, pure logic | DAG flatten, timestamp units, wire shapes |
| Application | use-cases, ports | session restore, send message, list chats |
| Infrastructure | adapters | HTTP transport, socket.io, SQLite, Ollama, future server store |
| Presentation | FFI, CLI, SwiftUI, later web | `dokk-core` FFI, `dokk-cli`, `apple/**` |

Canonical seams to **extend**, not replace:

- `Transport` trait (`dokk-owui`)
- `DokkSessionStore` (Keychain / DEBUG-sim file store)
- realtime / socket.io seam

Phase R is refactor-only. Known bugs (UC-9 REST SSE, 401-for-unknown-chat,
pin nanoseconds, toggle-only pins) stay until the owned server can fix
them at the root.

Frozen files (`lib.rs`/`mod.rs`, `Cargo.toml`s, `Cargo.lock`,
`Package.swift`, `DokkBridge.swift`, `tokens.json`, `openapi-subset.json`,
`Makefile`, `ci.yml`, `scripts/**`) will need Phase R edits. Each edit
gets a diff summary and an explicit user OK before it lands.

## Owned-server decisions (proposed)

Host facts that drive the choices: one Linux box, 18 GiB RAM, SQLite WAL
already in production, 1 user, 13 chats, no knowledge bases, no mcpo, no
open-terminal, no server Ollama, remote OpenAI-compatible models, Tailscale
serve on `:8443`. See inventory.

### Database: keep SQLite for v1

| Option | Pros | Cons |
|---|---|---|
| **SQLite WAL (chosen)** | Live data is already SQLite; copy-migrate is a file problem; personal concurrency is tiny; backup = file copy | WAL discipline required; weaker multi-writer story later |
| Postgres | Better multi-user spaces later | New service on a host that has none; migration tax now |

Revisit Postgres only if household multi-user spaces need concurrent
writers. Until then, own the schema in Rust (`rusqlite` or `sqlx` sqlite).

### Embeddings / vectors: keep Chroma files readable; server owns retrieval

Live: `VECTOR_DB=chroma`, tiny `chroma.sqlite3`, zero knowledge rows.
v1 server should read/write the same knowledge + files layout the
migrated DB expects, and keep a local embedding model path
(`BAAI/bge-small-en-v1.5` is the persistent config). A later switch to
`sqlite-vec` is allowed if Chroma-in-Rust is the long pole.

### MCP: interop first, replace later

Nothing is deployed (`tool_server.connections=[]`). Owned server speaks
the same tool-server connection config OWUI uses, so mcpo can be added
without a client change. A Rust MCP bridge can replace mcpo after chat
parity.

### open-terminal: optional interop

Not deployed. Do not block cutover on it. If remote shell returns, it is
a server-side tool the completions loop calls (rule 3).

### oikb: required integration

oikb is **not** on rocket-server today. The owned server must implement
the HTTP surface oikb already uses, so stock `oikb` can sync into Dokk
knowledge bases:

- `POST /api/v1/knowledge/{id}/sync/diff` (vendor `routers/knowledge.py:2016`)
- `POST /api/v1/knowledge/{id}/sync/cleanup` (`:2147`)
- `POST /api/v1/files/` with `knowledge_id` + `file_hash` metadata
- directory create / KB file list endpoints oikb’s client calls

Auth: REST `sk-` API keys remain valid for oikb (rule 2: keys never go to
socket.io). After the server speaks that API, run oikb as a sidecar
(systemd unit in-repo) for folder/repo sync. Do not reimplement oikb’s
49 connectors inside Dokk.

### Supervision, exposure, secrets

- systemd units live in-repo; install needs user sudo
- Keep Tailscale serve `:8443` → `127.0.0.1:<dokk-server>`; do not enable
  Funnel; do not disturb `:443` study/drive
- Config: env file mode 0600 on the server; zero secrets in git
- Staging bind: a different loopback port (proposed `127.0.0.1:18080`)
  and **no** Tailscale remap until cutover
- First ops task after approval: dated copy of `data/` including WAL/SHM
  (no automated backup exists today)

### Auth migration

Verify bcrypt **and** argon2 hashes (`utils/auth.py:200-221`). Live hashes
are bcrypt. PKCE native sessions, 15-minute access tokens
(`ACCESS_TOKEN_MAX_AGE` default `15m`), refresh/revocation, `sk-` REST
keys. CLI session on the Mac is currently expired.

### Completions

Owned server runs the agentic loop. Clients keep rule 3: `stream: true`,
`session_id` = live socket sid, new chat = `parent_id: null` and
`chat_id` omitted. Fix UC-9 on the server so REST SSE is not silently
empty; keep client socket-first until clients update.

## Web app (proposed)

| Option | Pros | Cons |
|---|---|---|
| **Svelte 5 + Vite (chosen)** | tokens.css already generated; OWUI’s UI is Svelte, so reference and optional copy are cheap; small personal app | Another JS toolchain in CI |
| Reuse OWUI SvelteKit tree | Fastest visual parity | Pulls vendor frontend architecture and branding work into Dokk |
| Dioxus / Leptos | Shares Rust | Weaker chat/markdown ecosystem; slower parity |

Parity before divergence: login, model picker, streaming chat. Atomic
components, P4 states, tokens-only styling. Web gates in CI: install,
typecheck/lint, component tests, production build.

Copying OWUI frontend snippets is allowed under the personal-use
directive; provenance still goes in the module map.

## Native-everywhere

macOS + iOS + CLI remain first-class now. Windows/Linux/Android stay
later work on the same Rust core. They are not Phase R or cutover
blockers.

## Out of scope until asked

- Public internet exposure / Funnel
- Decommission of `open-webui.service`
- Live DB overwrite
- Postgres
- Replacing Mac Ollama fallback

## Approval

User approved 2026-12-23: this scope, SQLite + Chroma-keep + oikb HTTP
compatibility + Svelte 5 web, the file-length caps, and the Phase R plan
in `docs/plans/phase-r-architecture.md`. After merge, Phase R starts with
gates; frozen-file diffs still come back for OK before landing.
