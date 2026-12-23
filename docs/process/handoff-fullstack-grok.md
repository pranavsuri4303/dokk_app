# Handoff prompt — full-stack transition (Grok Build)

Copy everything below the line into the receiving agent. Supersedes
`handoff-wave2a-external.md` (thin-client Wave 2a): the product direction
changed by user directive 2026-12-23 — Dokk owns the ENTIRE stack.

---

You are taking over **Dokk** at `/Users/pranav/Developer/dokk_app` (GitHub
`pranavsuri4303/dokk_app`, branch `main`, HEAD `76c6da7`) and executing a
product-direction change: from "thin native client to a self-hosted Open
WebUI server" (Path A) to **owning the whole stack** — port and integrate
Open WebUI's backend, frontend, database, and integrations into this repo as
Dokk-owned services, ship a Dokk web app, and keep the existing native
macOS/iOS apps, shared Rust core, and CLI as first-class clients of the
owned server. The user wants their own web app and their own server, not a
rented one. Expand the binding plan accordingly; do not silently keep Path A.

## Authority and safety

- The user grants you access to the production host `rocket-server` (SSH,
  Tailscale tailnet `falcon-lydian`) to inventory, manage services, stage
  migrations, and deploy. Verify access first; record what works.
- DESTRUCTIVE or production-affecting actions (stopping/replacing the live
  service, dropping/overwriting the live DB, DNS/tailscale cutover, deleting
  data) require explicit user confirmation: ask, or print the exact command
  for the user to run. Stage everything against COPIES first.
- Zero secrets in repo, logs, fixtures, tests. Tokens/hashes never echoed.
- `~/.zshenv`, `~/.config/git/config` on the Mac are READ-ONLY (Nix).
  `source "$HOME/.cargo/env"` in every shell call. `gh` is 1Password-wrapped
  and needs a TTY: print commands for the human instead of running them.

## Step 0 — Inventory what is running ("idk what is running rn")

Produce `docs/infra-inventory.md` from live observation, not assumption:
- rocket-server: known baseline to VERIFY — bare-metal systemd
  `open-webui.service`, install at `/home/pranav/open-webui` with `.venv`,
  data at `/home/pranav/open-webui/data/webui.db` (SQLite, WAL), serving
  `127.0.0.1:8080` exposed as `https://rocket-server.falcon-lydian.ts.net:8443`
  via tailscale serve; single admin user `pranasuri@icloud.com`; password
  hashes bcrypt (argon2 supported by config). Enumerate ALL services/ports
  (mcpo, open-terminal, ollama, anything else), tailscale serve/funnel config,
  certs, DB size/table counts, cron/backups, env/config files (redact values).
- Mac: Dokk demo apps (`build/DokkMac.app`, iOS sim), `dokk` CLI creds at
  `~/.dokk/credentials.json`, local Ollama `localhost:11434`.
- Record versions, PIDs, unit files, restart policies, and what depends on
  what. This inventory is the migration source of truth.

## Step 1 — Scope, plan, and legal (user-approved before code moves)

- Write `docs/plans/scope-2026-12-23-full-stack.md`: the new binding scope.
  Supersede Path A in `CLAUDE.md` and `docs/plans/full-client-port.md` via
  branch + PR; the user approves the merge. Keep everything still valuable:
  the five API contract rules become the INTERNAL client↔owned-server
  contract; Rust core/FFI/SwiftUI/CLI stay as the client layer; design
  tokens, gates, packs, merge-train discipline stay.
- LEGAL GATE — `vendor/open-webui/LICENSE` is the "Open WebUI License":
  (1) retain copyright notice in source redistributions, (2) reproduce it in
  binary distributions/docs, (3) no endorsement using contributor names,
  (4) MATERIAL: altering/removing "Open WebUI" branding is prohibited EXCEPT
  (i) ≤50 end users (natural persons with direct access) in any rolling
  30-day period, (ii) prior written permission, or (iii) enterprise license.
  Therefore: a Dokk-branded web app is lawful ONLY while exception (i) holds
  — implement a tracked end-user count and a gate that blocks rebrand beyond
  50 without permission; otherwise keep OWUI branding visible. Honor
  `LICENSE_HISTORY` for prior-licensed materials. Record obligations and the
  counting mechanism in `docs/legal.md`. Ported code keeps provenance
  (file-level map to pinned SHA `dd63cdd5ee1124ca10ac73bdea8fae7744dc5be5`).

## Step 2 — Target architecture (decide in the scope doc, with tradeoffs)

Monorepo layout proposal: `server/` (ported FastAPI backend, owned alembic
migrations, owned systemd units + config), `web/` (ported SvelteKit frontend
→ Dokk web app within the license exception), `crates/` (Rust client core +
UniFFI + CLI + macOS-only tools, unchanged role), `apple/` (native apps),
`docs/`, `scripts/`. Decide and justify: SQLite-keep vs Postgres (current DB
is SQLite WAL; multi-user spaces planned); process supervision; tailscale
exposure and certs; secrets/config management; where RAG/embeddings, MCP
(mcpo), open-terminal live in the owned stack; background jobs/sockets.
`vendor/open-webui` submodule stays SHA-pinned as REFERENCE — never modify
it; porting means copying into `server/`/`web/` with a provenance manifest,
then diverging deliberately.

## Step 3 — Port and stand up a staging owned server

Copy backend (`backend/open_webui`, requirements locks, migrations, socket
event machinery) and frontend (`src/` SvelteKit) into the repo; make it
build/run from the repo (venv or uv, node/pnpm for web). Bring up a STAGING
instance against a COPY of `webui.db` and copied file blobs; run the upstream
test suite (pytest) plus smoke tests (auth, chats DAG, completions streaming
over socket.io, knowledge/RAG, files). Add server gates to CI: pytest,
lint/type checks, migration check, web build + svelte-check. Keep the live
rocket-server untouched until cutover is approved.

## Step 4 — Data migration and cutover (user-approved, reversible)

Migrate users + password hashes (bcrypt/argon2 both verify), sessions, chats
(DAG intact), knowledge bases + file blobs, prompts/memories/notes/settings,
tags/folders/pins. Dry-run with row counts + checksums; write rollback plan;
cutover window confirmed by the user; repoint web + native apps + CLI to the
owned server; keep the old service read-only fallback until sign-off, then
decommission per user instruction. Update `docs/infra-inventory.md` and
`docs/release.md`-style runbooks for the owned deployment.

## Step 5 — The Dokk web app

Port the SvelteKit frontend as the floor (P1: OWUI is the floor, not the
ceiling): build pipeline in-repo, Dokk design tokens where the license
exception allows, P4-quality states, then native-grade improvements the
upstream lacks. It must reach feature parity with the native apps' current
surface (chat streaming, model picker, login) before divergence work starts.
Deploy under tailscale with the owned server; document run instructions.

## Step 6 — Client layer continuity and divergence roadmap

- Existing Rust core/FFI/SwiftUI/CLI must keep working against the owned
  server unchanged (same API surface). Contract slices' `x-source` now cite
  `server/` ported code (with vendor-pin provenance) — update, don't invent.
- Open debt carries over: `docs/tech-debt.md` (TD-1 comment pass, TD-5
  real-device signing, TD-6 CLI ask socket path, TD-7 polish non-blockings).
- `docs/upstream-candidates.md` CHANGES MEANING: oddities formerly reported
  upstream are now FIX-IT items in the owned backend (P6 root-cause rule):
  REST SSE silent on new-chat, 401-for-unknown-chat, nanosecond pin
  timestamps, toggle-only pin routes — fix at the root server-side with
  tests, and keep client normalizations until clients update.
- Version policy: no automatic upstream bumps; deliberate cherry-picks from
  the pinned reference with provenance; record decisions in the scope doc.
- Then resume coverage expansion (former Wave 2a/2b/2c domains) as OWNED
  features: workspace CRUD, collab read surfaces, agentic render-only
  surfaces (R8: no client-side tool orchestration), admin/assess.

## Process (binding, unchanged where still applicable)

Branches `feat|fix|chore|docs|refactor|test|build/<kebab-slug>`; Conventional
Commits, atomic; never commit to main; checkpoint only after gates green;
ff-only merge train; reviewer pass per lane (contract rules + wire shapes +
license compliance); deterministic gates before LLM review; findings
propagate same-day into owning artifacts (slices, packs, coverage, debt,
legal, inventory); comments lean (density ratchet); packs per lane in
`docs/agents/`; worktree-isolated lanes; integrator merges one at a time.

## Known traps (paid for in production; client AND server side)

- New-chat text deltas route ONLY via socket.io; REST SSE carries 0 chunks
  (now fixable server-side — see UC-9). Observe sockets until Done, ≥90 s.
- `session_id` on completions = live socket.io sid; omitted when no socket;
  never fabricated. `sk-` API keys: REST only, never socket.io.
- Access tokens 15-min TTL; refresh revocation ⇒ re-login UX, never silent
  empty lists. `loginState()` is flow-only; restore stored sessions at init;
  the PKCE flow task flips the phase itself (polling is a complete consumer).
- Message timestamps Unix SECONDS, chat timestamps MILLISECONDS, pin
  timestamps NANOSECONDS; unknown chat id ⇒ 401 not 404.
- `ENV=prod` disables `/openapi.json`; contract lives in-repo, cited.
- Sim keychain rejects ad-hoc signatures (-34018); fake-team entitlements
  break SpringBoard launch; DEBUG-sim uses FileSessionStore behind the seam.
- SQLite WAL concurrency; alembic head discipline; bcrypt vs argon2 hash
  schemes both verify; tailscale cert renewal; systemd restart ordering.
- Swift callbacks off-main ⇒ @MainActor hops; never block main on async FFI.

## Execution order and definition of done

0 inventory → 1 scope+legal (user approves) → 2 architecture decisions →
3 staging port green → 4 migration dry-run + user-approved cutover →
5 web app parity → 6 client continuity + fix-it backlog + coverage waves.
Each step ends with: gates green, docs updated, a short handoff note, and
(user-approved where destructive) the next step unblocked. Do not skip the
user approvals: scope merge, rebrand beyond license exception, cutover,
decommission.
