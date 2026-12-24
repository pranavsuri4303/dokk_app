# CLAUDE.md — Dokk engineering playbook

Dokk is an open-source (MIT) AI workspace. Binding scope:
`docs/plans/scope-2026-12-23-full-stack.md` as amended by
`docs/plans/scope-2026-12-24-open-source.md` — owned Rust server, owned
Postgres database (Supabase-connectable), own web app, existing macOS/iOS
apps + Rust client core + CLI as first-class clients; Android/Linux/Windows
native apps follow on the same core. Open WebUI v0.14.3
(`vendor/open-webui`, SHA `dd63cdd5`) is the behavioral reference; copying
material where it saves time is authorized with notices (`docs/legal.md`);
`vendor/` stays unmodified and unshipped. Phase R (architecture refactor)
is complete — live reference: `docs/architecture.md`. Next phase: owned
Rust server (scope Step 3), with a cross-platform design-system spike
ahead of the web app. Native-everywhere remains the platform goal
(`docs/plans/scope-2026-12-23-native-everywhere.md`). The five contract
rules are the v1 baseline for the internal client↔owned-server API;
evolution follows the amendment (versioned cited slices, never invented
fields). Product/code naming goes Dokk-native; OWUI-reference removal is
tracked tech debt (`docs/tech-debt.md`).

## Architecture — Path A: thin client + Mac-native power

> **Superseded 2026-12-23** by the full-stack scope above. Path A text
> below is historical until the Phase R doc restructure. Do not start
> new work that assumes Dokk must never rebuild the server.

The server is the single source of truth for backend AI state. Dokk consumes server
capabilities and never reimplements them; Dokk adds only what a server cannot provide.

**Owned by Open WebUI on rocket-server (never rebuild in Dokk):**

- Authentication and user management (native PKCE client sessions)
- Chat history, persistence, and cross-device sync (DAG-structured)
- RAG and Knowledge Bases (open-webui / oikb)
- MCP integrations via mcpo (GitHub, Slack)
- Remote shell and file access to the Mac via open-webui / open-terminal
- Cheap subagents, exposed as Open WebUI Workspace Models

**Owned by Dokk:**

- Shared Rust core: `crates/dokk-owui` (pure-Rust OWUI client) → `crates/dokk-core`
  (UniFFI boundary) → XCFramework; transport is an async trait and stays WASM-ready
- `crates/dokk-local`: macOS-only tools — git browsing via `gix`, PTY via
  `portable-pty`, local Ollama fallback (`http://localhost:11434`)
- Native SwiftUI apps: `apple/macOS`, `apple/iOS`, shared code in `apple/Shared`
- Single-source design system: `design/tokens.json` → `scripts/gen-tokens.py` →
  `apple/Shared/Theme/DokkTheme.swift` + `design/generated/tokens.css`
- First-class CLI: `crates/dokk-cli`, binary name `dokk`

## The 5 mandatory Open WebUI v0.14.3 API contract rules

> **Non-negotiable.** Every change that touches `crates/dokk-owui`, `crates/dokk-core`,
> `crates/dokk-cli`, or `apple/**` is reviewed against these five rules. Violations are
> blocking findings from the `reviewer` agent. The versioned contract lives in
> per-domain slices at `docs/api/domains/<domain>.json`, aggregated into
> `docs/api/openapi-subset.json` by `make contract` (generated — never hand-edit).
> During the port transition (until Phase 0.6 of the port plan lands) the existing
> `docs/api/openapi-subset.json` remains the interim contract; known-invented fields
> are flagged in `docs/plans/audit-2026-12-23.md`.

> **1. Chat history is a DAG, not a list.** `chat.history.messages` is a UUID-keyed map;
> each message carries `parentId` / `childrenIds`, and the active pointer is camelCase
> `history.currentId`. A message's `timestamp` is **Unix SECONDS**; a chat's `timestamp`
> is **MILLISECONDS**. Flatten `currentId → root` inside `dokk-owui` with full unit tests
> (branching, mid-branch `currentId`, orphan nodes) BEFORE anything crosses UniFFI.
>
> **2. Auth is split.** `sk-...` API keys work for REST but **NOT** for `/ws/socket.io`.
> Real-time streaming requires Open WebUI native-client PKCE sessions:
> `POST /api/v1/auths/sessions/requests` → loopback `127.0.0.1` callback → access token
> auto-refreshed every 15 minutes. Never point an API key at the socket.io transport.
>
> **3. The agentic loop is server-side.** `POST /api/chat/completions` MUST include
> `chat_id`, `id`, and `stream: true` so Open WebUI runs its own
> MCP / RAG / open-terminal / subagent loop and streams deltas over `/ws/socket.io`
> (`events:chat` join). New conversations use the vendor-native new-chat path:
> `parent_id: null` with `chat_id` omitted; the server assigns and persists the
> chat (vendor `main.py:1238`, `1329-1330`, `1407+`). Existing chats always carry
> `chat_id`. `session_id` is the **socket.io connection id (sid)** —
> required whenever a realtime connection exists, omitted when no socket is
> connected, and NEVER fabricated (vendor ground truth: audit §2.1).
> Dokk never orchestrates tools, RAG, or agents client-side.
>
> **4. `/openapi.json` is disabled in prod** (`ENV=prod`) on rocket-server.
> The versioned contract moves to per-domain slices at `docs/api/domains/` in
> Phase 0.6 of the port plan (aggregate `docs/api/openapi-subset.json` becomes
> generated via `make contract`); until then the existing hand-curated
> `openapi-subset.json` is the interim contract. NEVER invent undocumented
> fields; anything not in the contract is treated as absent. **Ground truth:** every
> contract field must cite the vendored server source
> (`vendor/open-webui`, SHA-pinned to v0.14.3) via `x-source`, or a recorded live
> observation. The vendor source outranks any hand-written contract text.
>
> **5. Subagents are Open WebUI Workspace Models on rocket-server.** Dokk selects them by
> model id and renders their tool / citation events natively. There is no client-side
> agent loop and no Dokk-side subagent registry.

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
- **Process:** lanes branch `feat/<domain>-<layer>`, work in isolated worktrees,
  pass `make check` + reviewer APPROVE, and merge one at a time via the
  integrator's merge train (plan §7). Merges and pushes execute after explicit
  operator checkpoint approval (2026-12-24 directive); `gh` PR commands, when
  wanted, are printed for the user's TTY.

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
- **Deterministic checks before LLM checks (P7).** Lint, tests, CI, and
  scripts are cheaper and faster than LLM review: every check that can be a
  gate must be one (citation validation, secret greps, token drift, coverage,
  wire-shape tests). LLM review is for judgment scripts cannot encode. Keep
  architecture and process machinery minimal — no speculative seams, no tech
  debt; plan ahead so gates catch drift before review.

## Build and test commands

```sh
source "$HOME/.cargo/env"   # only if cargo is not on PATH

make fmt          # cargo fmt --all
make fmt-check    # fail if unformatted
make lint         # clippy --workspace --all-targets -- -D warnings
make test         # cargo test --workspace
make tokens       # regenerate design token outputs
make tokens-check # fail if generated token outputs are stale
make check        # fmt-check + lint + test + tokens-check + contract-check + secret-check (what CI runs)
make release      # gate + parallel platform artifacts → build/release/v<version>/ (docs/release.md)
make cli ARGS="models"             # cargo run -p dokk-cli -- <args>
cargo run -p dokk-cli -- ask "..." # direct CLI invocation
make ffi          # ./scripts/build-xcframework.sh → Swift XCFramework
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
- Server: `https://rocket-server.falcon-lydian.ts.net:8443/` — Open WebUI v0.14.3,
  reachable only over the `falcon-lydian` Tailscale tailnet.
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
  ff-merge reviewed lanes into `main`, and push (including `main`) — but ALWAYS
  explicitly ask the operator at each checkpoint (commit-ready, merge-ready,
  push-ready) and act only on that approval. One approval covers the checkpoint
  it was asked for, not later ones. Direct commits to `main` stay forbidden
  (ff-merge of reviewed branches only); `gh` still needs the user's TTY.
- Never commit secrets: `.env`, API keys (`sk-...`), PKCE tokens, Tailscale keys.
  Zero secrets in logs, fixtures, or test data. `.gitignore` excludes them; reviewers
  still treat any leaked secret as a blocking finding.

## Rust lint policy

- Workspace-wide `clippy::pedantic` and `unsafe_code = "deny"` (root `Cargo.toml`
  `[workspace.lints]`), enforced via `[lints] workspace = true` in every crate.
- `#![forbid(unsafe_code)]` at the crate root of `dokk-owui` and `dokk-cli`.
  `dokk-core` may only relax via a justified inline annotation if UniFFI scaffolding
  requires it.
- All clippy warnings are errors (`-D warnings`) in CI and must pass locally before
  any checkpoint commit.
