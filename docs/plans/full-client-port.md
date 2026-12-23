# Plan v2 (FINAL) — Dokk full client coverage of Open WebUI v0.14.3

> **Scope superseded 2026-12-23** by
> `docs/plans/scope-2026-12-23-full-stack.md`. This plan remains the
> coverage-wave and invariant record. Path A / “server keeps owning
> execution” is no longer product authority. Phase R runs first
> (`docs/plans/phase-r-architecture.md`); coverage waves resume as owned
> features after the owned server exists.

Status: finalized 2026-12-23 after four audits (see `audit-2026-12-23.md` —
the findings register and wire ground truth; referenced below as **AR §n**).
Supersedes v1. Scope decisions locked with the user:

1. **Full client coverage** — typed Rust clients for the whole OWUI v0.14.3 API
   surface + real socket.io realtime + FFI/CLI/native screens. The server keeps
   owning execution (agentic loop, RAG, auth backend). CLAUDE.md Path A and the
   five contract rules stay law.
2. **Chat-first wedge, then fan out** in sub-waves of ≤6 domains.
3. **Reference = git submodule** `vendor/open-webui`, SHA-pinned to
   `dd63cdd5ee1124ca10ac73bdea8fae7744dc5be5` (tag v0.14.3). No `branch` tracking
   line. Every worktree runs `git submodule update --init --depth 1` before use.

**Ground-truth rule (new, binding):** the vendored server source is the evidence
for every contract field; the old hand-curated `openapi-subset.json` contained
invented fields (AR §1) and is rewritten from vendor citations in Phase 0.6.
Live-server observation (Lane 1.6) confirms behavior; nothing ships on assumption.

## 0. Product principles (binding — above all porting mechanics)

Dokk is a feature-rich, easy-to-use product that *extends* Open WebUI. We mine
OWUI for ideas, wire shapes, and proven UX — we are not cloning its web UI, and
its feature set is not our ceiling.

- **P1 — OWUI is the floor, not the ceiling.** Domain parity is the baseline.
  Dokk-native features (§5.4) are first-class work, never deferred because
  "OWUI doesn't have it." When OWUI's UX is weak (branch navigation, diff
  review, keyboard flow), Dokk improves on it rather than copying it.
- **P2 — Layering & type hygiene.** Wire types (`dokk-owui` serde structs)
  never cross UniFFI and never reach SwiftUI. FFI records are the *product
  API*; core normalizes server quirks (OR-style output items, sequence
  bookkeeping, timestamp units) so UI consumes clean view models. A server
  wire change must be absorbable in one layer.
- **P3 — Clean homes for new capability.** `dokk-owui` stays a pure OWUI
  client. Dokk-native cross-platform logic → `dokk-core` services; Mac-only →
  `dokk-local`; UI → `apple/Shared/Features/<F>/`. New capability = additive
  module behind an existing seam (Transport, RealtimeTransport, session
  store, resource pattern, FFI registry) — never a seam rewrite. If a feature
  needs a new seam, that's an integrator design decision, not a lane improvisation.
- **P4 — UX quality bar (every UI lane).** Loading / empty / error states
  distinct and designed; cancellation everywhere; keyboard navigation;
  tokens-only styling; accessibility labels; no stale-state races.
  "It compiles" is not "it's done" — J7 reviews against this bar.
- **P5 — Upgradeable by construction.** Vendor SHA pin + per-domain contracts
  + layered types mean an OWUI version bump is a re-mine-and-diff procedure
  (§7.1), not a rewrite. Dokk tracks the server; it doesn't fossilize it.
- **P6 — Root cause over symptom; OWUI is not excused** (user directive
  2026-12-23). Problems are fixed at their root — including when the root is a
  contract, plan, register, or process doc (precedent: A5/§2.1). When OWUI
  behavior doesn't make sense, even a shipped feature, Dokk addresses it
  rather than copying it: normalize in the owning layer with vendor evidence,
  improve natively (P1), and record in `docs/upstream-candidates.md` for
  upstream / §7.1 bump action. Server-owned execution and vendor/
  immutability still hold (rules 3/5, R8). Findings propagate the same day
  into contracts, agent packs, invariants, skills, and job cards (§7.0).
- **P7 — Deterministic gates first; minimal machinery** (user directive
  2026-12-23). Lint, tests, CI, and scripts are cheaper and faster than LLM
  checks: any check that can be encoded as a gate MUST be one (citation
  file:line validation, secret greps, token drift, coverage, wire-shape
  tests); LLM review is reserved for judgment a script cannot encode. Keep
  architecture, abstractions, and process machinery minimal — no speculative
  seams, no accumulating tech debt; plan ahead so gates catch drift before
  it reaches review.

---

## 1. Coverage surface

~45 routers (`main.py:796-864` at the pinned SHA). Coverage per domain =
**contract → owui client → FFI → CLI → native UI**, tracked in `docs/coverage.md`
(matrix initialized in Phase 0.7 with the *actually implemented* items marked:
PKCE primitives, chats list/get + DAG, models list, SSE completions).

| Wave | Domains |
|---|---|
| Spine (Phase 1) | auths (rewrite), chats, models, completions, **socket.io realtime**, folders, pins |
| 2a-1 workspace | knowledge, prompts, memories, notes, files, search |
| 2a-2 workspace tail | tasks, utils |
| 2b-1 collab | channels, comments, notifications, users, groups, teams (read-only) |
| 2b-2 media | images, audio, videos, artifacts, canvases (render-only) |
| 2c-1 agentic surface | tools, mcp, skills, functions, evaluations, apps — **read/list/detail/render only** |
| 2c-2 agentic tail | automations, calendars, pipelines, system_model, templates, sessions — read-only |
| 2c-3 admin/assess | configs (read), activity, mfa, machines, runtimes, tether, health (read); analytics/scim/saml stub-only |
| **Phase 3 macOS-native (M3/M4)** | dokk-local FFI wiring, git browser UI, PTY terminal UI, Ollama fallback, `repo-context`, patch-along diff-review UX, token audit, branch-policy CI |

**R8 (new): Wave 2c and all agentic-surface domains never expose execute-tool /
tool-orchestration / client-side agent endpoints.** Subagent invocation stays
model-id selection (rule 5). Every completions-touching lane cites its rule-3
quad tests. Creation/editing UIs only for workspace-class domains (2a).

---

## 2. Invariants (embedded by reference in every worker prompt)

Single source: `docs/agents/_invariants.md` (created Phase 0.7).

- **R1 — Domain-file ownership.** A lane edits only:
  `crates/dokk-owui/src/resources/<d>.rs` (+ its tests),
  `crates/dokk-core/src/ffi/<d>.rs`, `crates/dokk-cli/src/cmd/<d>.rs`,
  `apple/Shared/Features/<D>/**`, **`docs/api/domains/<d>.json` (lane-owned)**,
  `docs/agents/<d>.md`, and lane-declared fixture dirs
  (`crates/dokk-owui/tests/fixtures/<d>/`). Exception (worker-packs audit
  2026-12-23): the auths lane also owns `crates/dokk-owui/src/auth.rs` — PKCE
  primitives predate the resources/ restructure and stay at crate top level.
- **R2 — Shared-file freeze after Phase 0.** Integrator-only: all `lib.rs` /
  `mod.rs`, `Cargo.toml`s, `Cargo.lock`, `Package.swift`, `main.rs`,
  `DokkBridge.swift`, `design/tokens.json`, `docs/api/openapi-subset.json`
  (generated), `Makefile`, `ci.yml`, `scripts/**`. Need a dep/token/shared edit →
  stop, message integrator; never edit, never resolve conflicts yourself.
- **R3 — Contract-first, per-domain files.** `docs/api/domains/<d>.json` is the
  source of truth (lane-owned, append-only). The aggregate
  `docs/api/openapi-subset.json` is **generated on main only** by the integrator
  (`make contract`, glob discovery — no shared manifest). Lane branches run
  `make contract-check` which validates **domain files only**; aggregate
  freshness is checked on main. Every field cites `x-source:
  vendor/open-webui/...:line` or a Lane-1.6 live observation. No client code
  merges before its contract file.
- **R4 — Wire-shape tests mandatory.** Every endpoint: MockTransport test
  asserting method, exact path, query encoding, body field spellings, timestamp
  units, and auth routing (`AuthKind`). Copy `chats.rs`/`completions.rs` patterns
  *as corrected in Phase 0.2*.
- **R5 — Flat FFI types only.** Unit-explicit names; no HashMaps/generics across
  the boundary; unbuilt features return `DokkError::Unimplemented{hint}`.
  **Record naming registry** (`docs/agents/_records.md`, Phase 0.4): one
  `Dokk<Name>` per concept, pre-declared; collisions resolved by integrator.
- **R6 — Stub convention.** No `todo!()`/`unimplemented!()` (clippy `-D warnings`
  kills them). Stubs return `Err(OwuiError::NotImplemented(...))` /
  `DokkError::Unimplemented`.
- **R7 — WASM-readiness.** Everything native-only in `dokk-owui`
  (`HttpTransport`, `PkceFlow`, socketio/tungstenite) is
  `#[cfg(not(target_arch = "wasm32"))]`; traits stay ungated. CI enforces
  `cargo check -p dokk-owui --target wasm32-unknown-unknown`.
- **R8 — No client-side orchestration** (see §1).
- **R9 — Secrets.** Zero tokens/keys in argv, logs, fixtures, errors. Fixture
  scrub checklist: access/refresh tokens, emails, names, chat/message content,
  titles, file paths, avatars, server URLs. Reviewer secret-scans every fixture
  addition. App sessions: Keychain; CLI: 0600 atomic file.

---

## 3. Phase 0 — sequential PRs (integrator + T1/T2 agents; NO swarm yet)

Each PR: branch from main, atomic Conventional Commits, `make check` green,
reviewer APPROVE, PR merged by the user (§8). Order is binding — fixes land
before patterns get copied by 40 lanes.

**0.1 `chore/port-scaffold-base`** — vendor submodule (SHA-pinned, shallow);
`.gitignore` += `.claude/worktrees/`; plan + audit register committed;
CLAUDE.md/SPEC.md amendments (rule 4 → domains dir + generated aggregate; R1–R9;
wave table; ground-truth rule).

**0.2 `fix/pre-port-baseline`** — the AR §2 fix backlog, as atomic commits
(may split into 0.2a auth / 0.2b transport+completions / 0.2c CLI security /
0.2d Swift concurrency if review size demands):
- **auth.rs rewritten to the vendor PKCE flow** (AR §1): request
  `{name, redirect_uri, state, code_challenge}` → `{session_id}`; approve URL
  `{base}/auth/sessions/{id}`; exchange `POST /sessions/exchange`; refresh
  `POST /sessions/refresh` with idempotent `request_id`; `SessionTokens` gains
  `session_id` + `refresh_expires_at`; explicit expiry units (A4); single-flight
  refresh + refresh-token preservation (A8); loopback hardening — loop until
  valid `GET /callback`, state validated **before** success page (A14);
  no browser-marker headers (test-asserted).
- completions: `[DONE]` terminates the stream (A7); `stream:true` enforced in
  serialization (A25); messages built from flattened DAG + new prompt (A13);
  real `session_id` threaded, never fabricated (A5).
- transport: connect/request/stream-idle timeouts (A16); path-segment encoding
  helper + UUID validation (A17/A18).
- error.rs: snippet scrubbing; core logs status only (A11).
- CLI: secure 0600 atomic credential writes + redacted Debug (A9);
  `--api-key-stdin` (A10); Ctrl-C cancellation; `status` refreshes first (A21);
  env fallback wired or removed (A27).
- Swift: task storage/cancellation, `.task(id:)`, empty≠error (A22).
- Tests rewritten to vendor spellings (A3/A19/A26) — the old contract's
  `timestamp`-ms/`before`/`after`/`PATCH /{id}` claims are **deleted as inventions**.

**0.3 `refactor/owui-seams`** — `resources.rs` → `resources/` per-domain files +
stubs for all domains (R6); `OwuiClient` accessors (`client.chats()` etc.) with
existing methods kept as delegators (CLI/FFI callers unbroken); generic
`send_json` helper; **`TransportBody::{Empty, Json, Bytes{content_type, bytes},
Multipart{parts}}`** + optional headers + query builder on `TransportRequest`;
MockTransport records body kind/content-type, query-aware routes, auth-route
guard, **scripted chunked stream mock** (split UTF-8/JSON) (A20);
`RealtimeTransport` WS seam trait (object-safe, async, ungated) +
`socketio.rs` stub. **Amended 2026-12-23 (spike verdict supersedes the
original `tokio-tungstenite` (rustls) line):** per
`docs/spikes/socketio-client.md`, adopt `socketio-next =0.2.1` (exact pin,
rustls, live-verified vs python-socketio 5.16.2) behind the seam instead of
hand-rolling on tokio-tungstenite. No socket dependency lands in 0.3 — the
dep + MSRV 1.80→1.85 bump arrive via the integrator's dedicated
`chore/deps-socketio` PR before Lane 1.1. Concrete native clients stay
`#[cfg(not(target_arch = "wasm32"))]` (R7); the trait and stub are ungated.

**0.4 `refactor/core-seams`** — `lib.rs` → `ffi/` modules + stubs;
`pub(crate) dispatch` helper + documented per-domain `impl DokkController`
block pattern; `DokkError` pre-declared variants (NotFound, Conflict,
Permission) + mapping rule; record registry; **`src/bin/uniffi-bindgen.rs`**
(unblocks `make ffi`); `uniffi.toml` with `ffi_module_name = "DokkCoreFFI"`.
**Packaging spike amendments** (`docs/spikes/apple-packaging.md`): bindgen bin
uses `uniffi::uniffi_bindgen_swift()`; script flags `--swift-sources --headers
--modulemap --module-name DokkCoreFFI --modulemap-filename module.modulemap`
(the current `generate --module-name` is invalid in 0.33); copy header +
modulemap into each slice staging dir; **omit `--xcframework`** (emits
`framework module`, wrong for `-library -headers`); output to `apple/Binaries/`.

**0.5 `refactor/cli-seams`** — `cmd/` modules; shared `src/client.rs`
(auth/session/refresh helper extracted from `main.rs`) so domain commands never
touch frozen files.

**0.6 `feat/contract-domains`** — `docs/api/domains/{auths,chats,models,
completions,knowledge,health}.json` rewritten from vendor citations (AR §1);
`scripts/gen-contract.py` (stdlib-only, deterministic, glob discovery, sorted
output — mirrors gen-tokens conventions); `make contract` / `contract-check`
**added to `make check`**; aggregate regenerated.

**0.7 `chore/ci-and-worker-kit`** — CI: wasm32 check job; `swift build` job
(mock bridge era); contract-check; hardcoded-color/spacing grep on `apple/**`;
PR branch-name check; `scripts/requirements-dev.txt` (pinned
`python-socketio==5.16.2`, `python-engineio==4.15.1`) for the Lane 1.1 fixture;
`docs/coverage.md` initialized; **worker kit**: `docs/agents/_invariants.md`,
`_records.md`, skills `/contract-slice`, `/port-domain`, `/merge-train`,
`/lane-review` (§6); design-system agent pre-adds Wave-2 tokens (incl. bubble
metrics for A23).

---

## 4. Phase 1 — chat-first wedge (6 lanes, worktree-isolated)

| Lane | Worker | Job (pinned designs) | Owned files | Exit |
|---|---|---|---|---|
| **1.1 realtime** | T1 opus `socketio-engineer` | **AMENDED by spike** (`docs/spikes/socketio-client.md`): adopt **`socketio-next =0.2.1`** (rustls, exact pin, live-verified vs python-socketio 5.16.2) behind the `Realtime` trait, native-only cfg/feature keeping dokk-owui WASM-ready. Crate owns EIO4/v5 framing, websocket-only connect, heartbeat, reconnect+backoff. Dokk owns: CONNECT auth `{"token":…}` + `auth_with` rotation from the shared token store; `user-join {auth:{token}}` in-place rotation; `events:chat {chat_id,data:{type:"join"}}` boolean ack + re-join after reconnect; **`events` envelope** `{chat_id,message_id,data:{type,data}}` → redesigned `RealtimeEvent` (Delta/ReasoningDelta/Snapshot/ToolItem/Source/Status/Done/Error/Title) with **sequence tracking + gap→resync**. No browser markers. MSRV 1.80→1.85 + dep pin land via integrator `chore/deps-socketio` PR before this lane. | `socketio.rs`, `realtime.rs`, `tests/fixtures/realtime/` | Wrapper unit tests (auth rotation, resync, rejoin); integration test vs pinned python-socketio echo fixture (env-gated, explicit skip) |
| **1.2 chats** | T2 rust-core | `page`/`limit` pagination (+sort/status/include_*), `POST /{id}` merge update, DELETE→bool, `/params` `/tags` PATCHes, pinned list; folders + pins domains per vendor (AR §1) | `resources/{chats,folders,pins}.rs` + contracts + tests | mock wire tests per endpoint |
| **1.3 models** | T2 rust-core | `GET /models/{id}`, metadata surface; resolve trailing-slash question with 1.6 evidence | `resources/models.rs` + contract | mock tests |
| **1.4 FFI session+streaming** | T1 `ffi-streaming-engineer` | `DokkController::login()` (URL surfacing + loopback), **`SessionStore` seam in dokk-core with the Keychain implementation in Swift** (packaging spike: ad-hoc signing pins Rust-side Keychain ACLs to a per-build cdhash → prompts every rebuild; Data Protection keychain needs entitlements ad-hoc can't carry — tokens cross via callback/JSON seam), session-aware constructor, shared refresh loop (REST+socket); **sync callback interface** `DokkEventListener::on_event(DokkStreamEvent)` (UniFFI 0.33 callbacks are `Sendable`, arrive off-main — never call back while holding Rust locks) invoked from tokio task reading broadcast; `subscribe → handle`, explicit `cancel()`; completions use real session_id + DAG messages | `ffi/{session,chat,realtime}.rs` | bindings smoke; Swift `AsyncStream` bridge test |
| **1.5 app skeleton** | T2 swift-apple + integrator Package edits | Package layout (AR §3 + packaging spike, verified): `apple/Binaries/DokkCore.xcframework` binaryTarget `DokkCoreFFI` + bindings target `DokkCore` at `apple/Bindings/` (gitignored); `DokkShared` (Shared/), `DokkBridge` (Bridge/, deps Shared+Core), executables `DokkMac`/`DokkiOS`; modulemap module name = `ffi_module_name` = generated import = `DokkCoreFFI`; **remove hand-written mirror types**, `DokkCoreBridge` over generated types; `@main` apps; `@Observable` migration; conversation view with live streaming + cancel/retry; `scripts/bundle-mac-app.sh` (spike-verified: release binary via `--show-bin-path`, Info.plist, **resource bundles at .app root** — `Bundle.module` fatal pitfall, ad-hoc codesign); iOS sim: `swift build --triple arm64-apple-ios17.0-simulator --sdk <iphonesimulator>` + flat .app + `simctl install/launch` (verified); `swift test` is host-only — simulator tests via xcodebuild | `apple/Bridge/`, `apple/macOS/`, `apple/iOS/`, `Features/Chat/`, `scripts/bundle-mac-app.sh` | **M2 exit**: macOS streams real completion w/ tool/citation events; iOS sim runs; `make app` produces launchable .app |
| **1.6 live verification** | T2 `live-verifier` | `dokk login` PKCE vs rocket-server; refresh verified via **clock-injectable unit tests + accelerated manual procedure** (not a 15-min wall wait); `models/chats/ask` **SSE** round-trip; capture scrubbed fixtures (R9); record live evidence for contract notes (models slash, expiry units) | `cmd/verify.rs`, `tests/fixtures/live/`, contract `x-dokk-note`s | M1 minus socket criterion; evidence recorded |

Merge train: **1.2 → 1.3 → 1.6 → 1.1 → 1.4 → 1.5**. M1's socket.io criterion is
checked at 1.5's exit (after 1.1+1.4), not by 1.6. R6-style drift: Phase 0 fixes
only what vendor source proves; 1.6 records live confirmations; any code change
goes through the owning domain lane, never cross-lane edits.

---

## 5. Phase 2 — swarm waves; Phase 3 — macOS native

One **Workflow run per sub-wave** (§1 table, ≤6 domains each), `pipeline()` with
no barriers; concurrency cap ≈ min(16, cores−2) ≈ 10 on this machine — stated
explicitly in every workflow script.

### 5.0 Orchestration scale — 20–30 concurrent agents (user directive 2026-12-23)

The per-workflow cap is ~10 on this machine, so scale comes from **three
concurrent top-level Workflow runs** per wave plus direct background agents:

- **W1 Rust lanes**: owui + ffi + cli stages for the wave's domains (~10 agents).
- **W2 Apple lanes**: UI stages + app packaging (~8 agents).
- **W3 spikes + verification + review pool**: repo spikes (§5.5), wire-verifiers,
  lane-reviewers (~6–10 agents).
- Total 20–30 in flight. LLM agents are API-bound; the contended resource is
  **builds**. All cargo/swift builds go through `scripts/gate.sh` which
  `flock`s `.git/dokk-build.lock` — builds serialize, thinking/writing stays
  parallel. Shared `CARGO_HOME` registry; per-worktree target dirs; integrator
  checks disk budget before each wave.
- **Teams**: each sub-wave has a T2 lead coordinating its domain lanes via
  SendMessage; the reviewer pool is shared across W1/W2. Leads never edit
  frozen files; they escalate to the integrator.
- **Head start**: J1 contract-mining and J9 context packs for later waves are
  read-only vendor research — they may run during Phase 0/1 in parallel with
  everything else (outputs land in lane branches, merged by the train).

### 5.1 Worker tiering (model tier matches job difficulty)

| Tier | Model/effort | Jobs | ~Share |
|---|---|---|---|
| T0 integrator | main session | orchestration, frozen files, merge train, conflicts, Workflow calls | 1 |
| T1 specialists | opus / sonnet+high | 1.1, 1.4, transport seam, Phase 0 restructures | 5% |
| T2 coders | sonnet, `rust-core`/`swift-apple`/`mac-tools` | domain clients+tests, FFI, interactive UI | 35% |
| T3 fast workers | **haiku, effort low** | contract mining, CLI subcommands, read-only screens, fixture scrubbing, context packs | 60% |
| T4 verifiers | sonnet-low, read-only | wire-shape refutation, five-rules review | per lane |

**Tier enforcement (incident 2026-12-23):** `CLAUDE_CODE_SUBAGENT_MODEL` in
settings env silently overrides BOTH agent frontmatter and explicit `model`
params — it forced every agent onto one flash model until removed from
`~/.claude/settings.json` (env is cached at session start; restart applies).
Binding rules:
- Every Agent/Workflow spawn passes an explicit tier (`model` + `effort`) per
  job card; frontmatter is a fallback, never the guarantee.
- Integrator verifies per lane before merge: extract `"model":"…"` from the
  lane transcript; mismatch with the job card's tier = blocking finding.
- Never set `CLAUDE_CODE_SUBAGENT_MODEL` globally. Alias map on this machine
  (verified from `~/.claude/settings.json` 2026-12-23 spike): haiku→qwen3.8-flash,
  sonnet→deepseek-v4-pro, opus→qwen4-max (`ANTHROPIC_DEFAULT_*_MODEL`).
  **Settings are truth, this map is a snapshot** — aliases drift (the earlier
  sonnet→glm-5.4 line was stale); re-read settings at wave start and verify
  lane transcripts against the live map.
- Version caveat: Claude Code 2.1.187 (nix) — the env var empirically beat
  frontmatter/params here (current docs rank it third; it is also the
  allowlist-fallback target). `/tasks` model display needs 2.1.242+, effort
  param 2.1.292+; until updated, transcript grep is the verification method.
  `CLAUDE_CODE_ALWAYS_ENABLE_EFFORT=1` set so effort tiers apply to gateway
  model IDs. Built-in Explore resolves to the opus alias on gateways — use
  explicit cheap-tier agents for searches.

### 5.2 Job cards

| # | Worker | Tier | Input → Output | Gate | Escalation |
|---|---|---|---|---|---|
| J1 | contract-miner | T3 | vendor `routers/<d>.py`+`models/<d>.py` + exemplar → `domains/<d>.json` w/ x-source citations | `make contract-check` | ambiguous pydantic → `needs_human`, T2 takes over |
| J2 | owui-coder | T2 | pack+contract+exemplar → `resources/<d>.rs` + wire tests | `cargo test -p dokk-owui` + clippy | shared-file need → stop, message integrator |
| J3 | ffi-coder | T2 (low effort for CRUD) | J2 types + registry → `ffi/<d>.rs` | `cargo check -p dokk-core` + bindgen smoke | events surface → raise effort |
| J4 | cli-coder | T3 | exemplar `cmd/chats.rs` → `cmd/<d>.rs` + parse tests | `cargo test -p dokk-cli` | ambiguity → T2 |
| J5 | swift-coder | T2 interactive / T3 read-only | bindings + pack + exemplar → `Features/<D>/` tokens-only | `swift build` + hardcoded-value grep + **P4 UX checklist** (states/cancel/keyboard/a11y) | missing token → integrator → design-system |
| J6 | wire-verifier | T4 | **gate bundle + flagged items** → serde-vs-pydantic judgment only → `{verdict, mismatches[]}` (adversarial refute) | judgment | mismatch → back to J2 |
| J7 | lane-reviewer | T4 reviewer | lane diff + **gate bundle + J6 verdict** → APPROVE/REQUEST_CHANGES (judgment-only, `/lane-review`) | five rules + R1–R9 | blocking → rework |
| J8 | fixture-scrubber | T3 | live JSON → scrubbed fixtures (R9 checklist) | secret grep | unscrubbable → discard |
| J9 | context-briefer | T3 | vendor+contract → `docs/agents/<d>.md` | integrator spot-check | once per domain pre-lane |
| J10 | coverage-keeper | script | `check-wire-coverage.py` report → coverage matrix counts | `make wire-coverage-check` | — |

Pipeline: `J9 → J1 → J2 → gates → J6 → J3 → [J4 ‖ J5] → gates → J7 → integrator merge`.
**Deterministic gates front-run every LLM stage** (spike 2026-12-23): the gate
bundle (`make check` + frozen-files + wasm) runs once per lane head; J6/J7
receive it and judge only what scripts cannot encode — they never re-run or
re-derive gate decisions. J6 between owui and FFI so extraction errors never
cross the boundary. Executable templates: `scripts/workflows/precut-research.js`
(J9+J1 head start) and `scripts/workflows/wave-runner.js` (journal-idempotent
lanes; `scripts/wave-journal.py` persists verdicts in the git common dir so a
session restart skips finished stages — incident 3 root fix).
Fast-worker QC: schema validation + deterministic gates; **two gate failures →
sonnet replaces haiku on the same card; never blind retry.**

### 5.3 Phase 3 lanes (M3/M4 + diff UX)

- `mac-tools` (T2): dokk-local FFI surface (cfg-macos flat types via dokk-core),
  Ollama fallback in model list when server unreachable.
- `swift-apple` (T2): git status/diff browser UI (gix), embedded PTY terminal UI.
- `rust-core` (T2): `dokk repo-context` (gix-backed compact summary).
- `swift-apple` + `rust-core`: **patch-along diff review UX** — server-proposed
  hunks rendered inline, per-hunk accept/reject, gix context; execution stays
  server-side (SPEC.md:28).
- integrator + design-system: token 100% audit, branch-policy CI, docs complete.

### 5.4 Beyond-OWUI product backlog (P1 — seed, not committed scope)

Dokk-native features run through the **same lane machinery** (job cards,
worktrees, reviewer gates) with `docs/agents/<feature>.md` packs; they own
`dokk-core` service modules / `dokk-local` / `Features/<F>/` and need **no
contract file** (contracts cover the server API only). Candidates, roughly
ordered by product value:

- **DAG-aware branch navigation** — visualize/switch/edit branches natively
  (the server stores the DAG; OWUI's web UX for it is weak). Pure Dokk win.
- **Command palette + global shortcuts** — keyboard-driven everything (SPEC
  target user); quick-ask from anywhere on macOS (menu bar item).
- **Offline-tolerant cache + outbox** — local read cache of chats/models and a
  queued-send outbox when rocket-server is unreachable (Ollama fallback
  already planned). Client caching is not server-state rebuilding.
- **Local full-text search across chats** — client-side UI index for instant
  search (distinct from server RAG/retrieval, which stays server-owned).
- **Native notifications** for completion/tool events via the realtime stream.
- **Drag-and-drop files** into conversations (multipart seam already built).
- **Multi-window / split chats** on macOS; per-chat model presets.
- **Patch-along diff review** (already Phase 3) is the flagship example of
  this category: server proposes, Dokk reviews better than the web UI can.

Guardrail: none of these may reimplement server-owned execution (rules 3/5,
R8). When in doubt, the integrator decides the home layer (P3).

### 5.5 Spike program — other repos to integrate/port from (user directive)

Timeboxed research agents (read-only in repo; scratch clones in /tmp) produce
`docs/spikes/<name>.md`: verdict **adopt / port-subset / reject**, integration
cost, maintenance health, license note, and the exact seam where it lands.
Adoption = integrator dependency PR between waves (R2). First spike batch
(launches immediately, parallel with Phase 0.2):

| Spike | Candidates | Question |
|---|---|---|
| socket.io client | `socketio-next`, `sioc`, `tf-rust-socketio` | adopt one vs hand-roll EIO4/v5 (Lane 1.1)? websocket-only, auth dict, acks, reconnect, rustls |
| Swift UI stack | SwiftTerm, MarkdownUI, Splash, KeyboardShortcuts, GRDB | terminal UI, message markdown/code rendering, global shortcuts, local cache/outbox/FTS search — buy vs build |
| Apple packaging | mozilla application-services, Ferrostar | UniFFI+SPM binaryTarget layout, Keychain session patterns, callback→AsyncStream bridges, .app bundle from SwiftPM (`make app`) |
| local search | tantivy vs GRDB FTS5 | client-side chat index (§5.4) — weight vs capability |
| Ollama client | `ollama-rs` | replace hand-rolled client in dokk-local? |

Spikes never block the critical path. **Verdicts landed 2026-12-23**
(`docs/spikes/README.md`): socket.io → **adopt `socketio-next =0.2.1`** (Lane
1.1 amended above); Swift stack → adopt SwiftTerm / MarkdownUI /
KeyboardShortcuts (macOS-only) / GRDB (Swift-layer cache+FTS), reject Splash /
tantivy / ollama-rs. Adoption order: MarkdownUI → KeyboardShortcuts → GRDB →
SwiftTerm, each via integrator dep PR + `/dep-audit`. Toolchain floor: Swift
≥6.2 locally satisfied (6.3.3); CI runner/Xcode bump in Phase 0.7.

---

## 6. Skills + LLM context layer (built Phase 0.7)

- `/contract-slice` — J1 job card: mining procedure, citation format
  (gate-enforced mechanics), `needs_human` protocol.
- `/port-domain <domain> <layer>` — J2–J5 lane-runner: owned files, exemplars,
  gates, stop conditions, journal recording. Workflow prompts stay short and
  point at the skill + `docs/agents/<d>.md`.
- `/merge-train` — integrator procedure (§7), journal-first restart recovery.
- `/lane-review` — J7 judgment-only checklist after the deterministic gate
  bundle; wired to `/owui-check` (which itself defers to `check-realtime.py`,
  `check-citations.py`, `check-wire-coverage.py`).
- Deterministic gate scripts (TD-2, landed): `check-citations.py`,
  `check-wire-coverage.py`, `check-comment-density.py` (ratchet baseline feeds
  TD-1), `check-frozen-files.py`, `check-realtime.py`, `swift-lint.sh`,
  `wave-journal.py` — all in `scripts/`, all in `make check` except
  frozen-files (lane-scoped) and the journal (workflow infrastructure).
- `docs/agents/_invariants.md` (**P1–P7 product principles** + R1–R9 + git
  rules), `_records.md` (registry),
  `<domain>.md` packs: endpoints, vendor pointers, unit/casing gotchas,
  exemplar paths, UI scope. Precision context, not repo rediscovery.

### 6.1 Security skill set (user directive — security-focused app)

Built in Phase 0.7 (informed by the skills-discovery spike), each a short
checklist skill usable by any worker and by J7:

- `/secret-scan` — diff-level scan: tokens, keys, verifiers, emails, fixture
  scrub verification (R9); runs on every lane and every merge.
- `/auth-review` — PKCE/session checklist: loopback-only, state-before-success,
  no browser markers, refresh single-flight, Keychain/0600 storage, no argv
  secrets, redacted Debug/errors.
- `/ffi-safety` — flat types, no panics across FFI, callback thread-safety,
  runtime discipline (no block_on-in-runtime), cancellation.
- `/dep-audit` — new dependency gate: maintenance, license, unsafe surface,
  rustls-only TLS, WASM impact (used by spike adoptions).
- `/swift-concurrency` — Sendable/@MainActor hops, task storage/cancellation,
  stale-state guards (P4).

### 6.2 AGENTS.md context files + token efficiency (user directive)

- **Per-crate `AGENTS.md`** (crates/*/AGENTS.md, apple/AGENTS.md): 30–60 lines
  each — ownership, seams, exemplars, gates, stop conditions. Workers read
  their crate's file + domain pack instead of exploring the repo. Mirrors the
  community AGENTS.md convention so any agent tooling finds them.
- **Model-tier alignment**: T3 haiku workers get *only* their job card + pack +
  exemplar (no repo tours); schema-enforced outputs; effort low. T2 gets pack +
  invariants. T1 gets full audit context. Prompts reference files by path
  instead of inlining content — context is pulled, not pushed.
- **Budget discipline**: waves declare a token budget; J10 coverage updates and
  secret greps are scripts, not LLM calls; verifiers read diffs, not whole files.

---

## 7. Git hygiene & process workflow (binding)

**Lane lifecycle:** claim (task board) → branch `feat/<domain>-<layer>` from
fresh main → worktree (`isolation: worktree`; `git submodule update --init
--depth 1` inside it) → contract → code → `make check` (+`swift build` for UI)
→ J6/J7 gates → hand to integrator.

**Merge train (`/merge-train`) — AUTO-MERGE (user-authorized 2026-12-23):**
one lane at a time, declared order. Integrator: rebase lane on main → re-run
gates → **re-review the rebase diff if conflicts were resolved** (approval
never survives a conflict resolution unreviewed) → on reviewer APPROVE + green
gate: `git checkout main && git merge --ff-only <lane> && git push origin main`
(fast-forward only — atomic commits survive; never force; never a direct
commit on main). `gh` PRs are optional records, never run non-interactively.
After merge: `make contract` + coverage update on main → cleanup:
`git worktree remove`, `git branch -d`, `git worktree prune` → next lane.
If push fails (auth/network), the merge stays local and the user is told the
exact push command — work never blocks on it.

### 7.0 Iterative hygiene loop (user directive)

After **every wave** (and mid-wave if friction spikes), a hygiene agent audits
the process itself: conflict count, rebase churn, gate failure causes, agent
retry/escalation rates, worktree/disk leftovers, coverage-matrix truthfulness,
contract drift, secret re-scan of main. Output: `docs/process/retro-<wave>.md`
with concrete amendments → integrator updates skills, `_invariants.md`, and
gate scripts the same day. The process is a product too: each wave should
merge cleaner than the last.

**Findings propagate the same day (P6, user directive 2026-12-23):** every
audit/mining/review finding updates its owning artifact — contract slice,
`docs/agents/<d>.md` pack, `_invariants.md`, skills, and Workflow job cards —
not just the task board or a retro note. Nonsensical OWUI behavior gets an
explicit resolution (normalize / improve / upstream candidate), never a
silent mirror.

- Never commit to main; never force-push; no merge commits on main.
- Conflicts in frozen files: lane stops, integrator resolves, reviewer re-reviews.
- `Cargo.lock`: pinned dependency superset in Phase 0; later additions =
  dedicated integrator `chore/deps` PR **between waves**, all lanes rebase after.
- Submodule: SHA-pinned, no branch line; dev-only (CI `submodules: false`).
- CI evolution (landed 2026-12-23 spike): workspace job installs nextest and
  runs `make check`; **swift job `needs: workspace` and runs `make ffi` first**
  (bindings/XCFramework are gitignored, generated in CI) with cargo/target/
  apple/.build caches; swift-format lint + token grep; wasm job unchanged;
  branch-name check passes head_ref via env (injection-safe). Aggregate
  freshness (`make contract-aggregate-check`) runs on main pushes only —
  lanes validate domain slices (`make contract-check`, R3).
- `make check` = fmt-check + lint + test (nextest+doctests) + tokens-check +
  contract-check (domain-safe) + secret-check + **citations-check +
  wire-coverage-check + comment-check + realtime-check + swift-lint +
  shell-check** (local gate ≡ CI gate; citations SKIP without vendor).

### 7.1 OWUI version-bump procedure (P5)

Integrator `chore/owui-bump-<version>` PR between waves: bump submodule SHA →
J1 miners re-mine changed domains (diff old vs new vendor routers) → contract
diff reviewed → affected domain lanes fix drift behind their own files →
review `docs/upstream-candidates.md` (carry unresolved items forward, close
entries the new version fixes) → `make check` + live smoke. Layering (P2)
guarantees a wire change is absorbed in `dokk-owui` + mappers, never in
SwiftUI.

---

## 8. Runnable artifacts (user directive — "I want apps I can run")

Every phase exit ships something the user can launch, not just green tests:

| Exit | Artifact | How to run |
|---|---|---|
| Phase 0 | `dokk` CLI release binary with working PKCE login | `cargo build --release -p dokk-cli` → `./target/release/dokk login` |
| Phase 1 | **`build/DokkMac.app`** — real chat list + live streaming | `make app` → `open build/DokkMac.app`; iOS: `make ios-sim` |
| each 2a/2b/2c sub-wave | refreshed `.app` with the wave's new screens + `scripts/demo.md` checklist | `make app && open build/DokkMac.app` |
| Phase 3 | `.app` with git browser, embedded terminal, Ollama fallback, diff review | same |

- `make app` (Phase 0.7 scaffolds, Lane 1.5 completes): auto-runs `make ffi`
  when artifacts are missing, then `swift build -c release --product DokkMac`
  + `scripts/bundle-mac-app.sh` (spike-verified end-to-end on Swift 6.3.3:
  binary via `--show-bin-path`, Info.plist, resource bundles at **.app root**,
  ad-hoc codesign) → `build/DokkMac.app`. No Xcode project required.
- `make demo` prints the current demo checklist for the latest artifact.
- Artifact smoke is part of every wave exit gate: the app launches and the
  wave's headline feature is clickable.

## 9. Verification & execution order

Per lane: `make check` + wire tests. Per wave: `swift build`, `make ffi` smoke,
reviewer APPROVE, `/owui-check` on cumulative diff, coverage matrix updated.
Live smoke per domain: `dokk <domain> list` vs rocket-server. End state: M1–M4
exit criteria checkable (M3/M4 via Phase 3), coverage matrix complete.

1. Phase 0 PRs 0.1 → 0.7 sequentially (§3), each user-merged via printed `gh` cmds.
2. Phase 1 lanes in worktrees; merge train §4.
3. Phase 2 sub-waves 2a-1 → 2a-2 → 2b-1 → 2b-2 → 2c-1 → 2c-2 → 2c-3, one
   Workflow run each.
4. Phase 3 lanes (parallel with 2c where independent).
5. Final: full live smoke + milestone checklist + docs.
