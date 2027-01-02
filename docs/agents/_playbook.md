# Dokk engineering playbook (harness-agnostic)

Canonical entry: [`AGENTS.md`](../../AGENTS.md). Nested crate cards live next to the code they own. This file is the harness-agnostic engineering playbook and the home of the five API contract rules.

Dokk is an open-source (MIT) AI workspace. Binding scope:
`docs/plans/scope-2026-12-23-full-stack.md` as amended by
`docs/plans/scope-2026-12-24-open-source.md` — owned Rust server, owned
Postgres database (Supabase-connectable), own web app, existing macOS/iOS
apps + Rust client core + CLI as first-class clients; Android/Linux/Windows
native apps follow on the same core. Open WebUI v0.14.3
(`vendor/open-webui`, SHA `dd63cdd5`) is the **wire-compat floor** (behavioral
parity reference only — Dokk's own server runs the agentic loop, see rule 3); copying
material where it saves time is authorized with notices (`docs/legal.md`);
`vendor/` stays unmodified and unshipped. Phase R (architecture refactor)
is complete — live reference: `docs/architecture.md`. The owned server and
web app exist; remaining product work is parity, cutover, and UI quality.
Native-everywhere remains the platform goal
(`docs/plans/scope-2026-12-23-native-everywhere.md`). The five contract
rules are the v1 baseline for the internal client↔owned-server API;
evolution follows the amendment (versioned cited slices, never invented
fields). Product/code naming goes Dokk-native; OWUI-reference removal is
tracked tech debt (`docs/tech-debt.md`).

## Architecture — full stack (live reference: `docs/architecture.md`, README diagrams)

Dokk owns the whole stack: an owned Rust server (`crates/dokk-server`, axum + sqlx +
pgvector) over owned Postgres, native macOS/iOS apps + CLI + web on a shared Rust core.
OWUI v0.14.3 is the behavioral reference, not a runtime dependency. Crates:
`dokk-domain` (wire/DAG types) · `dokk-client` (client SDK, WASM-ready) ·
`dokk-core` (UniFFI → XCFramework) · `dokk-server` (owned server) · `dokk-local`
(macOS-only gix/PTY/Ollama) · `dokk-cli` (binary `dokk`). Design system:
`design/tokens.json` → `scripts/gen-tokens.py` → `DokkTheme.swift` + `tokens.css`.
The agentic loop, RAG, MCP, and subagents run **server-side** (rules 3/5); clients never
orchestrate them. Dokk owns the server; Path A is historical only.

## The 5 mandatory Open WebUI v0.14.3 API contract rules

> **Non-negotiable.** Every change that touches `crates/dokk-client`, `crates/dokk-core`,
> `crates/dokk-cli`, `crates/dokk-server`, or `apple/**` must satisfy these five rules.
> Enforcement is **deterministic**: contract/citation/realtime gates + wire-shape and
> flow integration tests are the merge bar (operator directive 2026-12-24 — LLM review
> is no longer mandatory; it runs only on operator request). The versioned contract lives in
> per-domain slices at `docs/api/domains/<domain>.json`, aggregated into
> `docs/api/openapi-subset.json` by `make contract` (generated — never hand-edit).
> During the port transition (until Phase 0.6 of the port plan lands) the existing
> `docs/api/openapi-subset.json` remains the interim contract; known-invented fields
> are flagged in `docs/plans/audit-2026-12-23.md`.

> **1. Chat history is a DAG, not a list.** `chat.history.messages` is a UUID-keyed map;
> each message carries `parentId` / `childrenIds`, and the active pointer is camelCase
> `history.currentId`. A message's `timestamp` is **Unix SECONDS**; a chat's `timestamp`
> is **MILLISECONDS**. Flatten `currentId → root` inside `dokk-client` with full unit tests
> (branching, mid-branch `currentId`, orphan nodes) BEFORE anything crosses UniFFI.
>
> **2. Auth is split.** `sk-...` API keys work for REST but **NOT** for `/ws/socket.io`.
> Real-time streaming requires Open WebUI native-client PKCE sessions:
> `POST /api/v1/auths/sessions/requests` → loopback `127.0.0.1` callback → access token
> auto-refreshed every 15 minutes. Never point an API key at the socket.io transport.
>
> **3. The agentic loop is server-side and Dokk-owned.** `POST /api/chat/completions`
> stays the frozen OWUI wire-compat surface: it MUST include `chat_id`, `id`, and
> `stream: true` (new chats use `parent_id: null` with `chat_id` omitted; `session_id`
> is the socket.io connection id — real-or-omitted, never fabricated — vendor
> `main.py:1238`, `1329-1330`, `1407+`, audit §2.1). Dokk's server now runs the
> MCP / RAG / tool / approval / subagent loop itself (the DeepSeek-Harness-inspired
> agentic surface — see below); clients never orchestrate tools, RAG, or agents
> client-side (R8). The OWUI loop is a wire-compat floor, never a runtime dependency.
>
> **4. `/openapi.json` is disabled in prod** (`ENV=prod`) on rocket-server.
> The versioned contract moves to per-domain slices at `docs/api/domains/` in
> Phase 0.6 of the port plan (aggregate `docs/api/openapi-subset.json` becomes
> generated via `make contract`); until then the existing hand-curated
> `openapi-subset.json` is the interim contract. NEVER invent undocumented
> fields; anything not in the contract is treated as absent. **Ground truth:** every
> contract field must cite the vendored server source
> (`vendor/open-webui`, SHA-pinned to v0.14.3) via `x-source`, or a recorded live
> observation. The vendor source outranks any hand-written contract text. For the
> Dokk-native agentic surface (fields with no OWUI counterpart), fields cite DeepSeek
> Harness as a design reference (`dsh@0.4.0-rc.1 <path>:<lines>`) — a recorded design
> observation whose shape is validated by `check-citations.py`, not by vendor immutability.
>
> **5. Subagents are server-owned sessions, not client-registered models.** Dokk runs
> subagents as server-side subagent sessions with per-agent scopes. The OWUI "Workspace
> Model id" remains only a wire-compat mapping for OWUI clients; there is no client-side
> agent loop and no Dokk-side subagent registry.

## Dokk-native agentic surface (DeepSeek Harness reference)

Dokk's server owns the turn loop and an append-only session event log (plan:
`docs/plans/dsh-port-research-2026-12-28.md`; dispatch: `docs/plans/smart-subagents.md`).
New domains, each with a contract slice at `docs/api/domains/<domain>.json`:

| Domain | Owns |
|---|---|
| `agent` | turn → step → tool loop, session events, stream frames vs durable settlements |
| `approvals` | durable pending approvals: request/decide/audit, exact-call + state token, single-use |
| `mcp` | managed MCP fleet (stdio + streamable-HTTP), reconnect, `mcp__<server>__<tool>` naming |
| `workspaces` | project → environment → ordered dirs; session-environment |
| `search` | session full-text (trigram) + pgvector semantic; `hasMore`/`complete` stream |
| `compaction` | non-destructive shadow replacement + summary route |
| `aux-models` | per-task model/effort routing (titles, compaction, translation) |
| `forge` | git remotes/upstream/ahead-behind + GitHub URL recognition + worktree |

Per-domain instruction cards for these domains live in `docs/agents/<domain>.md`.

`forge`/git is Mac-local (`crates/dokk-local`); the rest are server domains. CUA
(`ComputerUse`) is a reserved capability seam, deferred; its loop/approval invariants
follow NOCA's five controls (separation of authority, observation-bound actions,
reconciliation-not-replay, exact-call approvals, evidence-gated completion).

## Full-client port — binding execution plan

The repo is executing `docs/plans/full-client-port.md` (v2, finalized 2026-12-23
after four audits; findings register: `docs/plans/audit-2026-12-23.md`). All
parallel/swarm work is governed by it. Key points every agent must know:

- **Product principles P1–P7** (plan §0): OWUI is the floor, not the ceiling —
  Dokk-native features are first-class; wire types never reach SwiftUI; new
  capability is additive behind existing seams; every UI lane meets the P4 UX
  quality bar; OWUI version bumps follow plan §7.1; fix problems at the root
  and address nonsensical OWUI behavior instead of copying it (P6);
  deterministic gates before LLM checks, minimal machinery (P7).
- **Invariants R1–R9** (plan §2, mirrored to `docs/agents/_invariants.md` in
  Phase 0.7): domain-file ownership, shared-file freeze (integrator-only),
  contract-first per-domain slices, mandatory wire-shape tests, flat FFI types,
  `NotImplemented` stubs (never `todo!()`), WASM cfg-gating, no client-side
  orchestration, zero secrets.
- **Reference source:** `vendor/open-webui` submodule, SHA-pinned to
  `dd63cdd5ee1124ca10ac73bdea8fae7744dc5be5` (v0.14.3). In a fresh worktree run
  `git submodule update --init --depth 1` before reading it. Never modify vendor/.
- **Process (deterministic-only swarm, operator directive 2026-12-24):** lanes branch
  `feat/<domain>-<layer>`, work in isolated worktrees, and pass the **deterministic merge
  bar** = `make check` + domain flow integration tests + HTTP smoke (`scripts/server-smoke.sh`
  for server lanes) + `make test-db` (PG suite vs db-up) for any lane touching
  `crates/dokk-server` (P0.3 — the local gate skips PG tests without
  `DOKK_TEST_DATABASE_URL`; CI `server-db`/`migrations` jobs run them). No mandatory
  per-lane LLM review. The integrator ff-merges lanes in
  dependency order via the merge train (plan §7); a **wave-level checkpoint** names all lane
  merges + push for the wave in one explicit operator approval. `gh` PR commands, when wanted,
  are printed for the user's TTY. Server port roadmap: `docs/plans/server-port.md`.

## Root-cause & deterministic-gates policy (binding — user directives 2026-12-23)

- **Fix problems at the root, never the symptom.** If the root cause lives in a
  contract, plan, register, or process doc, fix that artifact too — not just the
  code (precedent: audit A5/§2.1, where the register itself was the defect).
- **OWUI is not excused.** When Open WebUI behavior doesn't make sense — even a
  shipped "feature" (nanosecond pin timestamps, 401-for-unknown-chat,
  toggle-only pin routes) — address it, don't shy away: normalize it in the
  owning layer with vendor evidence, improve the UX natively (P1), and record
  it in `docs/upstream-candidates.md` for upstream / version-bump action
  (plan §7.1). "That's how OWUI does it" never justifies copying nonsense
  into Dokk. Server-owned execution and vendor/ immutability still hold
  (rules 3/5, R8).
- **Findings update the machinery.** Every audit/mining/review/retro finding
  propagates the same day into its owning artifact: contract slices,
  `docs/agents/` packs, `_invariants.md`, skills, and Workflow job cards.
  Routines and workflows are updated based on findings, not just noted.
- **Deterministic checks are the merge bar (P7, amended 2026-12-24).** Every check that
  can be a gate must be one (citation validation, secret greps, token drift, coverage,
  wire-shape tests, **flow integration tests**, HTTP smoke, PG store tests
  (`make test-db`), migration safety + schema drift). Convert what LLM review used
  to catch into tests — e.g. the PKCE `code_hash`/`user_id` bug class is caught by an
  end-to-end exchange flow test, not a reviewer. **Per-lane LLM review is removed**; it runs
  only on explicit operator request. Keep machinery minimal — no speculative seams, no tech debt.
- **Escalate architecture, don't symptom-patch (2026-12-24).** When a lane hits an
  architecture-level defect or a design decision (module structure, a seam, a nonsensical
  vendor behavior needing a root fix), STOP and escalate to the operator with options.
  Never paper over it with a small fix that creates a bigger problem later.
- **Minimal comments, extremely minimal md docs (2026-12-24).** Code comments: why over
  what, density ratchet holds the line. New md docs are lean — tables and job cards over
  prose; the README diagrams carry the architecture explanation.

## Build and test commands

```sh
source "$HOME/.cargo/env"   # only if cargo is not on PATH

make fmt          # cargo fmt --all
make fmt-check    # fail if unformatted
make lint         # clippy --workspace --all-targets -- -D warnings
make test         # cargo test --workspace
make tokens       # regenerate design token outputs
make tokens-check # fail if generated token outputs are stale
make check        # Mac gate: check-linux + swift-lint (fmt-check, lint, test, tokens-check, icons-check, contract-check, secret-check, citations-check, migration-safety-check, wire-coverage-check, comment-check, realtime-check, file-length-check, module-deps-check, ui-atomicity-check, scaffold-check, contrast-check, ui-tokens-check, shell-check, agents-check)
make check-linux  # Linux CI gate: make check without swift-lint
make release      # gate + parallel platform artifacts → build/release/v<version>/ (docs/release.md)
make cli ARGS="models"             # cargo run -p dokk-cli -- <args>
cargo run -p dokk-cli -- ask "..." # direct CLI invocation
make ffi          # ./scripts/build-xcframework.sh → Swift XCFramework

# Owned server (local testing ground)
make db-up        # docker compose -f docker-compose.dev.yml up -d --wait (pgvector:16, :5433)
make server       # ./scripts/dev-server.sh — runs dokk-server, auto-generates a dev JWT secret
make server-smoke # boots the binary + runs the end-to-end HTTP auth/PKCE flow
make db-reset     # destroy + recreate the disposable dev database
# Point a client at the local server: dokk --server http://localhost:18080 <cmd>
```

## Environment facts

- Dev machine: MacBook Pro M3 Pro, 18 GB, macOS 26.5, iTerm2.
- Rust via rustup (`rust-toolchain.toml` pins stable with rustfmt + clippy).
- Nix home-manager owns `~/.zshenv` and `~/.config/git/config`. These files are
  **READ-ONLY** — never modify them. Repo-specific git settings go in
  `/Users/pranav/Developer/dokk_app/.git/config` only.
- `gh` is wrapped through 1Password (`op plugin run -- gh`) and requires an
  interactive TTY. **NEVER run `gh` non-interactively** — it will hang or fail.
  Instead, print the exact `gh` command for the user to run themselves in iTerm.
- Server: `https://rocket-server.falcon-lydian.ts.net:8443/` — Dokk web UI and
  owned API, reachable only over the `falcon-lydian` Tailscale tailnet
  ([ops runbook](../ops-runbook.md)).
- Local fallback: Ollama at `http://localhost:11434`.
- Models on rocket-server: heavy = `qwen4-max`, `qwen3.8-max`, `deepseek-v4-pro`,
  `glm-5.4`; fast/subagent = `qwen3.8-flash`, `deepseek-v4.1-flash`, `qwen3.6-flash`.
- GitHub: private repo `pranavsuri4303/dokk_app` (origin), branch `main`.

## Mandatory git rules

- **Never commit directly to `main`** after the initial bootstrap commits.
- Always work on branches from an up-to-date `main`:
  `feat|fix|chore|docs|refactor|test|build/<slug>` (slug = kebab-case; prefixes
  match the blessed Conventional Commit types).
- Conventional Commits only: `feat|fix|chore|docs|refactor|test|build(scope):
  imperative summary`. Keep commits atomic — one logical change each.
- Checkpoint commits only after `make check` is green. A failing gate means no commit.
- Never `--force` push `main`.
- **Checkpoint approval (operator directive 2026-12-24):** the agent may commit,
  ff-merge gated lanes into `main`, and push (including `main`) — but ALWAYS
  explicitly ask the operator at each checkpoint and act only on that approval.
  A **wave-level checkpoint** that names every lane merge + push for the wave is one
  checkpoint (fewer interruptions); one approval covers exactly what it named, not
  later work. Direct commits to `main` stay forbidden (ff-merge of gated branches
  only); `gh` still needs the user's TTY.
- Never commit secrets: `.env`, API keys (`sk-...`), PKCE tokens, Tailscale keys.
  Zero secrets in logs, fixtures, or test data. `.gitignore` excludes them; reviewers
  still treat any leaked secret as a blocking finding.

## Rust lint policy

- Workspace-wide `clippy::pedantic` and `unsafe_code = "deny"` (root `Cargo.toml`
  `[workspace.lints]`), enforced via `[lints] workspace = true` in every crate.
- `#![forbid(unsafe_code)]` at the crate root of `dokk-client` and `dokk-cli`.
  `dokk-core` may only relax via a justified inline annotation if UniFFI scaffolding
  requires it.
- All clippy warnings are errors (`-D warnings`) in CI and must pass locally before
  any checkpoint commit.
