# Handoff prompt — Wave 2a (external agent, e.g. Grok Build)

Copy everything below the line into the receiving agent. Integrator: refresh
the STATE block (HEAD, lane status) immediately before sharing.

---

You are taking over execution of the next phase of **Dokk**, a native
macOS + iOS AI workspace (Windows/Linux/Android planned) in
`/Users/pranav/Developer/dokk_app` (GitHub `pranavsuri4303/dokk_app`, branch
`main`). Read this whole prompt, then the read-first list, before touching code.

## What Dokk is

A shared Rust core (`crates/dokk-owui` pure-Rust Open WebUI client →
`crates/dokk-core` UniFFI boundary → XCFramework) consumed by thin native
SwiftUI apps (`apple/macOS`, `apple/iOS`, shared `apple/Shared`) and a
first-class CLI (`crates/dokk-cli`, binary `dokk`). Path A: the self-hosted
Open WebUI **v0.14.3** server ("rocket-server",
`https://rocket-server.falcon-lydian.ts.net:8443/`, Tailscale-only) is the
single source of truth for backend AI state; Dokk never reimplements server
capabilities (auth, chat persistence, RAG, MCP, subagents) and adds only
native value. `crates/dokk-local` holds macOS-only power tools (gix, PTY,
Ollama fallback) — not in scope for this phase.

## STATE at handoff (integrator fills before sharing)

- HEAD: `59d998d` — Phase 1 wedge complete: PKCE sessions + refresh, chats
  DAG flatten, models, completions (vendor-native new-chat path), socket.io
  realtime streaming, folders, pins; CLI live suite; streaming chat UI.
- TD-3 demo verified live on macOS .app + iOS simulator + CLI.
- TD-4 verdict (live): on the new-chat path text deltas route EXCLUSIVELY via
  socket.io; REST SSE carries zero chunks. Socket-first is the architecture.
- Lane 1.5c demo polish MERGED (ef61219) + two post-review fixes (8449c48,
  59d998d): in-app PKCE login UI (SignInView), model picker, parser dedup
  (EventParsers.swift), DEBUG CLI seed removed, @AppStorage server URL;
  stored session restores at model init; the PKCE flow task flips
  login_phase itself so polling-only UIs complete after the browser
  callback. First launch shows sign-in; existing sessions persist.
- Open debt: `docs/tech-debt.md` (TD-1 comment pass, TD-5 real-device signing,
  TD-6 CLI ask socket path, TD-7 polish non-blockings). Upstream oddities: `docs/upstream-candidates.md`.

## Your mission: Wave 2a, in order, one sub-wave at a time

1. **2a-1 workspace:** knowledge, prompts, memories, notes, files, search.
2. **2a-2 workspace tail:** tasks, utils.

Per domain, the full vertical slice: contract slice → dokk-owui client +
wire-shape tests → flat UniFFI FFI → CLI subcommands → SwiftUI screens
(loading/empty/error states, design tokens only). Creation/editing UIs are
allowed ONLY for these workspace-class domains. End each sub-wave with a
refreshed `build/DokkMac.app` + iOS sim build and the `scripts/demo.md`
checklist executed, `docs/coverage.md` updated, and a short handoff note.

## Binding rules (violations are blocking)

The five OWUI contract rules (CLAUDE.md): (1) chat history is a UUID-keyed DAG
with `parentId`/`childrenIds`, `history.currentId`; message timestamps Unix
SECONDS, chat timestamps MILLISECONDS — flatten in dokk-owui with tests;
(2) `sk-` API keys work for REST only, NEVER socket.io — realtime needs PKCE
sessions with 15-min access-token refresh; (3) the agentic loop is
server-side: completions carry `chat_id`+`id`+`stream:true` (new chats:
`parent_id:null`, chat_id omitted), `session_id` = the live socket sid,
omitted when no socket, never fabricated; (4) never invent fields — every
contract field cites `vendor/open-webui` (SHA-pinned
`dd63cdd5ee1124ca10ac73bdea8fae7744dc5be5`) via `x-source` or a recorded live
observation; vendor source outranks prose; (5) subagents are OWUI Workspace
Models selected by model id — no client-side agent loop or registry.

Invariants R1–R9 (`docs/agents/_invariants.md`): domain-file ownership;
shared/frozen files (lib.rs/mod.rs, Cargo.tomls, Cargo.lock, Package.swift,
DokkBridge.swift, design/tokens.json, openapi-subset.json, Makefile, ci.yml,
scripts/**) are integrator-only — escalate, don't edit; contract-first
per-domain slices at `docs/api/domains/` aggregated by `make contract`
(never hand-edit the aggregate); mandatory wire-shape tests; flat FFI types;
`NotImplemented` stubs never `todo!()`; WASM cfg-gating; no client-side
orchestration (R8); zero secrets in code/logs/fixtures/tests.

Product principles P1–P7 (plan §0): OWUI is the floor not the ceiling; wire
types never reach SwiftUI; additive behind existing seams; P4 UX quality bar
on every screen; fix problems at the root including nonsensical OWUI behavior
(record in `docs/upstream-candidates.md`); deterministic gates before LLM
review; minimal machinery.

## Process

- Branches `feat|fix|chore|docs|refactor|test|build/<kebab-slug>` from
  up-to-date main; Conventional Commits, atomic; **never commit to main**;
  checkpoint only after `make check` is green; never force-push main.
- Merge one lane at a time, ff-only, after gates + a reviewer pass
  (five-rules + wire-shape audit). Rebase and re-gate before merging.
- `vendor/open-webui` is a submodule: `git submodule update --init --depth 1`
  in fresh checkouts; NEVER modify vendor/.
- `gh` is wrapped through 1Password and needs a TTY: never run it
  non-interactively — print the exact command for the human instead.
- `source "$HOME/.cargo/env"` in every shell invocation (state doesn't
  persist). `~/.zshenv` and `~/.config/git/config` are READ-ONLY (Nix).
- Builds: `make check` (fmt/clippy -D warnings/tests/tokens/contract/secret
  gates), `make ffi`, `make app` (release) / `DOKK_APP_CONFIG=debug make app`
  (demo), `make ios-sim`, `swift build && swift test` in `apple/`.
  clippy::pedantic workspace-wide; `unsafe_code` denied.
- Findings propagate same-day into their owning artifact: contract slices,
  `docs/agents/` packs, `docs/coverage.md`, `docs/tech-debt.md`,
  `docs/upstream-candidates.md`. Close debt by deleting the entry in the
  fixing commit.
- Comments lean: why-over-what; a comment-density ratchet gate enforces
  per-file baselines (zero-comment files stay zero-comment).

## Read first (in order)

1. `CLAUDE.md` — playbook, five rules, commands, environment.
2. `docs/plans/full-client-port.md` §0, §1, §2, §5, §7, §9 — principles,
   coverage table, invariants, wave mechanics, hygiene, execution order.
3. `docs/agents/_invariants.md` + `apple/AGENTS.md`.
4. `docs/api/domains/` (existing slices as exemplars) + `docs/coverage.md`.
5. `docs/tech-debt.md`, `docs/upstream-candidates.md`.
6. Exemplar vertical slice: chats/auths/completions/realtime across
   `crates/dokk-owui/src/`, `crates/dokk-core/src/ffi/`, `crates/dokk-cli/src/cmd/`,
   `apple/Shared/Features/Chat/`, `apple/Bridge/DokkCoreBridge.swift`.
7. Vendor routers for your domains under
   `vendor/open-webui/backend/open_webui/routers/` + `main.py:796-864`.

## Known traps (paid for in production debugging)

- REST SSE is silent on new-chat; observe socket.io until `Done`, with a
  window ≥90 s (agentic tool phase precedes the answer).
- Simulator keychain rejects ad-hoc signatures (-34018); fake-team
  entitlements make SpringBoard deny launch. DEBUG-sim uses
  `FileSessionStore` behind the `DokkSessionStore` seam — keep that switch.
- Access tokens expire in 15 min; the shared refresher handles it; expired
  refresh token ⇒ re-login UI, never a silent empty list.
- Unknown chat ids return 401 (not 404); pin timestamps are nanoseconds;
  pin routes are toggle-only — normalize in the owning layer, cite vendor.
- `session_id` must be the real socket sid; never fabricate.
- Swift callbacks from Rust arrive off-main: hop to @MainActor; never block
  the main actor on async FFI; cancel subscriptions off-lock.

## Definition of done per sub-wave

All domains' slices merged with green gates and reviewer APPROVE; coverage
matrix updated; CLI subcommands live-verified against rocket-server; macOS
.app + iOS sim rebuilt and demo checklist passed; debt/upstream registers
current; handoff note written for the next sub-wave (2b-1 collab is next
after 2a-2 — read-only domains, no creation UIs).
