# Handoff prompt — full-stack rewrite, architecture-first (Grok Build)

Copy everything below the line into the receiving agent. Supersedes all
earlier handoffs (thin-client Wave 2a, copy-port full-stack): user directives
2026-12-23 — personal-use product, full rewrite acceptable (Rust core),
architecture cleanup BEFORE implementation, Grok does the heavy lifting.

---

You are taking over **Dokk** at `/Users/pranav/Developer/dokk_app` (GitHub
`pranavsuri4303/dokk_app`, branch `main`) and executing a product-direction
change: from "thin native client to a self-hosted Open WebUI server" (Path A)
to a **personal-use, fully owned stack**. Rewrite — not copy-port — the
server core in Rust (the shared Rust core grows into the server), own the
database, ship your own web app, and keep the existing native macOS/iOS
apps, Rust client core, and CLI as first-class clients. Open WebUI v0.14.3
(`vendor/open-webui`, SHA-pinned `dd63cdd5ee1124ca10ac73bdea8fae7744dc5be5`)
is the BEHAVIORAL REFERENCE and migration source, not code to ship.

**Before any new implementation: refactor the existing repo's architecture.**
The user's explicit priority: monolith files split, clean architecture,
SOLID, proper abstractions, modular atomic UI, code quality/cleanliness,
and as much automation (gates/scripts/codegen) as possible. Grok does the
heavy lifting; the previous integrator session is idle until you hand back.

## Authority and safety

- User grants SSH access to production host `rocket-server` (Tailscale
  tailnet `falcon-lydian`) to inventory, manage services, stage migrations,
  deploy. Verify access first; record what works.
- DESTRUCTIVE / production-affecting actions (stop/replace live service,
  drop/overwrite live DB, tailscale cutover, delete data) require explicit
  user confirmation: ask, or print the exact command for the user to run.
  Stage against COPIES first.
- Zero secrets in repo/logs/fixtures/tests; tokens/hashes never echoed.
- Mac: `~/.zshenv`, `~/.config/git/config` READ-ONLY (Nix);
  `source "$HOME/.cargo/env"` every shell call; `gh` is 1Password-wrapped
  (TTY) — print commands for the human instead.

## Step 0 — Inventory what is running

Produce `docs/infra-inventory.md` from live observation:
- rocket-server baseline to VERIFY: bare-metal systemd `open-webui.service`,
  `/home/pranav/open-webui` + `.venv`, SQLite WAL DB at
  `/home/pranav/open-webui/data/webui.db`, `127.0.0.1:8080` exposed as
  `https://rocket-server.falcon-lydian.ts.net:8443` via tailscale serve;
  admin `pranasuri@icloud.com`; bcrypt hashes (argon2 config-supported).
  Enumerate ALL services/ports (mcpo, open-terminal, ollama, others),
  tailscale serve/funnel + certs, DB size/tables, backups/cron, config files
  (redact values), unit files/restart policies/dependencies.
- Mac: `build/DokkMac.app`, iOS sim app, `dokk` CLI (`~/.dokk/credentials.json`),
  local Ollama `localhost:11434`.
This inventory is the migration source of truth.

## Step 1 — Scope + legal (user approves before code moves)

- Write `docs/plans/scope-2026-12-23-full-stack.md` (new binding scope);
  supersede Path A in `CLAUDE.md` + `docs/plans/full-client-port.md` via
  branch + PR, user-approved merge. Keep what still serves: the five API
  contract rules become the INTERNAL client↔owned-server contract; design
  tokens; gates; packs; merge-train discipline; Rust client core/FFI/apps/CLI.
- LEGAL: product is PERSONAL USE (user + at most a household; ≤50 end users
  rolling 30d permanently satisfied). Open WebUI License clause 4 exception
  (i) therefore permits rebranding/rewrite freely; STILL honor clauses 1–3:
  retain copyright notice in source redistributions, reproduce in binary
  distributions/docs, no endorsement via contributor names; honor
  `LICENSE_HISTORY`. Record the personal-use declaration, the headcount
  assumption, and notice obligations in `docs/legal.md`. If the product ever
  opens beyond 50 users, rebranding rights lapse — gate that in docs, not code.
- Ported/rewritten behavior keeps provenance: map each owned module to the
  vendor file:lines it reimplements (the `x-source` discipline, now internal).

## Step 2 — PHASE R: architecture refactor (NO behavior change, gates first)

Measured monolith baseline (2026-12-23, `wc -l`, excluding generated bindings):
- Rust: `crates/dokk-owui/src/auth.rs` 1961; `socketio.rs` 1624;
  `resources/folders.rs` 1314; `transport.rs` 1167; `resources/chats.rs` 1140;
  `completions.rs` 1047; `crates/dokk-core/src/ffi/session.rs` 766;
  `dokk-owui/src/lib.rs` 732; `mock.rs` 689; `realtime.rs` 618;
  `dokk-local/src/git.rs` 584; `ffi/realtime.rs` 572; `resources/models.rs` 570.
- Swift: `ChatStreamModel.swift` 505; `ChatStreamView.swift` 343;
  `ChatListModel.swift` 296; `DokkCoreBridge.swift` 275; `ChatListView.swift` 262.

Do, in order:
1. **Land the automation first** (deterministic gates before any refactor):
   file-length ratchet with a committed baseline (per-file caps; new files
   capped hard, e.g. Rust ≤400 lines / Swift views ≤200 / models ≤300 —
   pick and justify in the scope doc); module-dependency checker (layer
   rules below); UI component-size/atomicity checks; keep existing gates
   (comment density, contract citations, wire-shape tests, secrets, tokens,
   fmt/clippy -D warnings). Wire all into `make check` + CI. Add a
   deterministic domain scaffolder: contract slice → client module + tests →
   FFI records → CLI subcommand → UI component stubs, so future domains
   arrive modular by construction.
2. **Clean architecture / SOLID**: layer the crates — domain (entities,
   value types, pure logic: DAG flatten, units, wire shapes) / application
   (use-cases, ports) / infrastructure (transport, socket.io, store, server
   adapters) / presentation (FFI, CLI, SwiftUI). Ports-and-adapters: the
   existing transport trait, `DokkSessionStore` seam, and realtime seam are
   the canonical pattern — extend it, don't invent parallel mechanisms.
   Dependency rule: inner layers never import outer; UI never sees wire
   types (P2); one reason-to-change per module; inject dependencies through
   seams, no global singletons beyond composition roots.
3. **Split the monoliths** along those seams, one atomic commit per split,
   tests green before/after, behavior identical (Phase R is refactor-only;
   fixes go to later phases). Update the ratchet baseline downward as splits
   land (`--update-baseline` style, same as comment density).
4. **Atomic UI**: SwiftUI (and later web) components as atoms/molecules/
   organisms — one component per file, tokens-only styling, P4 states
   (loading/empty/error) per organism; extract reusable atoms from
   ChatStreamView/ChatListView/SignInView; view models stay thin and
   testable with scripted fakes (existing test patterns are the exemplar).
5. **Frozen files** (lib.rs/mod.rs, Cargo.tomls, Cargo.lock, Package.swift,
   DokkBridge.swift, tokens.json, openapi-subset.json, Makefile, ci.yml,
   scripts/**) WILL need edits in Phase R — each requires explicit user
   approval (print the diff summary and ask); no silent frozen-file edits.
6. End Phase R with: all gates green, baseline ratchets tightened, an
   architecture doc (`docs/architecture.md`: layers, seams, module map,
   dependency rules, UI atomic taxonomy), and a handoff note.

## Step 3 — Owned-server architecture (decide in scope doc, then build)

Rust server workspace (e.g. `crates/dokk-server`) reimplementing OWUI backend
semantics from the vendor reference: native PKCE sessions + refresh/revocation,
chats DAG persistence, server-side agentic completions loop (MCP/RAG/tools),
socket.io event emission, knowledge/RAG pipeline, files/blobs, users/settings.
Decide with tradeoffs: SQLite-keep vs Postgres (multi-user spaces later);
embedding store; MCP bridge (mcpo replacement or interop); open-terminal
interop; supervision (systemd units owned in-repo); tailscale exposure/certs;
config/secrets management. The five contract rules govern the client↔server
API; server internals follow Phase R layering. Vendor Python stays reference
only — never shipped, never modified.

## Step 4 — Staging, data migration, cutover (user-approved, reversible)

Stand up staging owned server against a COPY of `webui.db` + blobs; migrate
users/hashes (bcrypt+argon2 verify), sessions, chats DAG, knowledge/files,
prompts/memories/notes/settings, tags/folders/pins; dry-run with row counts +
checksums; rollback plan; user-approved cutover window; repoint web + native
apps + CLI; old service read-only fallback until sign-off, then decommission
per user instruction. Runbooks + inventory updated.

## Step 5 — The Dokk web app (own, atomic-design)

Your own web app (framework decision in scope doc with tradeoffs; vendor
SvelteKit frontend is reference, not a copy obligation): atomic component
library sharing the design-token source where practical, P4 states, parity
with native apps' current surface (streaming chat, model picker, login)
before divergence. Deploy under tailscale with the owned server; run
instructions documented; web gates (build, type/lint, component tests) in CI.

## Step 6 — Divergence + coverage as owned features

`docs/upstream-candidates.md` becomes the server-side FIX-IT backlog (P6):
REST SSE silent on new-chat (UC-9), 401-for-unknown-chat, nanosecond pin
timestamps, toggle-only pin routes — fix at the root with tests; keep client
normalizations until clients update. Then expand coverage (former Wave
2a/2b/2c domains) as owned features via the scaffolder: workspace CRUD,
collab read surfaces, agentic render-only (R8: no client-side orchestration),
admin/assess. Open debt carries: TD-1 comment pass, TD-5 real-device signing,
TD-6 CLI ask socket path, TD-7 polish non-blockings.

## Process (binding)

Branches `feat|fix|chore|docs|refactor|test|build/<kebab-slug>`; Conventional
Commits, atomic; never commit to main; checkpoint only after gates green;
ff-only merge train; reviewer pass per lane (contract + wire shapes + license
+ architecture rules); deterministic gates before LLM review; findings
propagate same-day into owning artifacts; comments lean (density ratchet);
packs per lane in `docs/agents/`; worktree-isolated lanes; one merge at a time.
Phase R commits are refactor-only: no behavior change sneaks in.

## Known traps (paid for in production)

- New-chat deltas route ONLY via socket.io; REST SSE 0 chunks (UC-9, now a
  server fix-it). Observe sockets until Done, ≥90 s window.
- completions `session_id` = live socket sid; omitted when no socket; never
  fabricated. `sk-` keys: REST only, never socket.io.
- Access tokens 15-min TTL; revoked refresh ⇒ re-login UX, never silent empty
  lists. `loginState()` flow-only; restore stored session at model init; the
  PKCE flow task flips the phase itself (polling completes).
- Units: message SECONDS, chat MILLISECONDS, pin NANOSECONDS; unknown chat
  id ⇒ 401 not 404. `ENV=prod` disables vendor `/openapi.json`.
- Sim keychain rejects ad-hoc (-34018); fake-team entitlements break
  SpringBoard; DEBUG-sim FileSessionStore behind the seam — keep.
- SQLite WAL concurrency; alembic heads (vendor reference); bcrypt/argon2
  both verify; tailscale cert renewal; systemd ordering.
- Swift callbacks off-main ⇒ @MainActor; never block main on async FFI;
  cancel subscriptions off-lock.

## Execution order / definition of done

0 inventory → 1 scope+legal (user approves) → 2 PHASE R refactor (gates
first, user approves frozen-file edits) → 3 owned-server build → 4 staging +
migration + user-approved cutover → 5 web app parity → 6 fix-it backlog +
coverage waves. Each step: gates green, docs updated, handoff note, next step
unblocked only with required approvals. Never skip: scope merge, frozen-file
edits, cutover, decommission.
