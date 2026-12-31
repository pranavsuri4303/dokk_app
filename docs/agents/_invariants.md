# Dokk worker invariants (binding — embedded by reference in every lane prompt)

Single source for P1–P7 and R1–R9. Full rationale: `docs/plans/full-client-port.md`
§0/§2. Wire ground truth: `docs/plans/audit-2026-12-23.md` (AR §n). Vendor source
(`vendor/open-webui`, SHA `dd63cdd5`, v0.14.3) outranks any hand-written contract
text. Never modify `vendor/`.

## Product principles

- **P1** OWUI is the floor, not the ceiling. Parity is baseline; Dokk-native
  features are first-class; improve weak OWUI UX instead of copying it.
- **P2** Wire types never cross UniFFI and never reach SwiftUI. FFI records are
  the product API; core normalizes server quirks (units, casing, OR-shapes).
- **P3** New capability = additive module behind an existing seam (Transport,
  Realtime, session store, resource pattern, FFI registry). New seam = integrator
  decision, never lane improvisation. Homes: pure client SDK → `dokk-client`;
  cross-platform product logic → `dokk-core`; Mac-only → `dokk-local`; UI →
  `apple/Shared/Features/<F>/`.
- **P4** Every UI lane: distinct loading/empty/error states, cancellation,
  keyboard navigation, tokens-only styling, a11y labels, no stale-state races.
- **P5** Upgradeable by construction: vendor pin + per-domain contracts +
  layered types; version bumps follow plan §7.1.
- **P6** Fix at the root — including contracts/plans/registers/process docs.
  Nonsensical OWUI behavior gets normalized in the owning layer with vendor
  evidence and recorded in `docs/upstream-candidates.md`. Findings propagate
  the same day into their owning artifact.
- **P7** Deterministic checks are the merge bar (amended 2026-12-24): `make check`
  + domain flow integration tests + HTTP smoke. Convert what LLM review used to catch
  into tests. **No mandatory per-lane LLM review** — it runs only on operator request.
  Minimal machinery — no speculative seams, no accumulating tech debt.
- **P6-escalate (2026-12-24)** Architecture-level defects and design decisions
  (module structure, new seams, nonsensical vendor behavior needing a root fix) →
  STOP and escalate to the operator with options; never symptom-patch into a bigger
  problem later.
- **Style:** comments follow the keep-list in root `AGENTS.md`. Keep legal
  headers, foreign/vendor/protocol constraints, real public API contract docs,
  and issue/RFC links. Kill narration, banners, lane playbooks, and restated
  signatures. Keep real public `# Errors` / `# Panics` / safety docs. Do not
  strip those to hit the density cap (Phase R retro F1). Empty stub `# Errors`
  that only restate Always Unimplemented are not API contracts.

## Lane invariants

- **R1 Domain-file ownership.** A lane edits only:
  `crates/dokk-client/src/resources/<d>.rs` (+tests), `crates/dokk-core/src/ffi/<d>.rs`,
  `crates/dokk-cli/src/cmd/<d>.rs`, `apple/Shared/Features/<D>/**`,
  `docs/api/domains/<d>.json`, `docs/agents/<d>.md`,
  `crates/dokk-client/tests/fixtures/<d>/`. Exception: the auths lane also owns
  `crates/dokk-client/src/auth.rs` (PKCE primitives predate the resources/
  restructure and stay at crate top level).
- **R2 Shared-file freeze.** Integrator-only: all `lib.rs`/`mod.rs`,
  `Cargo.toml`s, `Cargo.lock`, `Package.swift`, `main.rs`, `DokkBridge.swift`,
  `design/tokens.json`, `docs/api/openapi-subset.json` (generated), `Makefile`,
  `ci.yml`, `scripts/**`. Need an edit there → STOP, message integrator.
- **R3 Contract-first.** `docs/api/domains/<d>.json` (lane-owned, append-only)
  before client code. Every field cites `x-source: vendor/open-webui/...:line`,
  a recorded live observation, or — for the Dokk-native agentic surface — a
  DeepSeek Harness design reference (`dsh@0.4.0-rc.1 <path>:<lines>`). Aggregate
  is generated (`make contract`), never hand-edited. Lanes run `make contract-check`.
- **R4 Wire-shape tests mandatory.** Every endpoint: MockTransport test
  asserting method, exact path, query encoding, body spellings, timestamp
  units, auth routing. Exemplars: `resources/chats.rs`, `resources/completions.rs`.
- **R5 Flat FFI types.** Unit-explicit names; no HashMaps/generics across the
  boundary; record names pre-declared in `docs/agents/_records.md`.
- **R6 Stubs** return `Err(DokkClientError::NotImplemented(...))` /
  `DokkError::Unimplemented{hint}` — never `todo!()`/`unimplemented!()`.
- **R7 WASM-readiness.** Native-only impls in `dokk-client` are
  `#[cfg(not(target_arch = "wasm32"))]`; traits ungated. Gate:
  `cargo check -p dokk-client --target wasm32-unknown-unknown`.
- **R8 No client-side orchestration.** No execute-tool/agent endpoints;
  subagents are server-owned sessions (rule 5); completions carry the rule-3 quad
  (`chat_id`, `id`, `stream:true`, real-or-omitted `session_id` — never fabricated).
- **R9 Zero secrets** in argv, logs, fixtures, errors. Scrub checklist: tokens,
  emails, names, chat content, titles, paths, avatars, server URLs. Sessions:
  Keychain (app) / 0600 atomic file (CLI). Gate: `scripts/secret-scan.sh`.

## The five OWUI contract rules (`docs/agents/_playbook.md` is law; summary)

1. Chat history is a UUID-keyed DAG map; `parentId`/`childrenIds`/`currentId`
   camelCase; message timestamp SECONDS, chat timestamp MILLISECONDS; flatten
   in `dokk-client` with unit tests before UniFFI.
2. `sk-` keys are REST-only; realtime needs PKCE sessions (15-min refresh).
3. Agentic loop is server-side and Dokk-owned; `POST /api/chat/completions`
   stays the frozen OWUI wire-compat quad; the Dokk-native agentic surface
   carries tools/approvals/RAG/MCP; `session_id` = socket sid (never fabricated).
4. `/openapi.json` disabled in prod; contract = per-domain slices with vendor
   citations; nothing undocumented exists.
5. Subagents are server-owned sessions; the OWUI Workspace Model id is a
   wire-compat mapping only; no client-side registry.

The Dokk-native agentic surface adds server domains `agent`, `approvals`, `mcp`,
`workspaces`, `search`, `compaction`, `aux-models`, and Mac-local `forge` — see
`docs/agents/_playbook.md` for the ownership table and the contract slices at
`docs/api/domains/<domain>.json`.

## Git + gates

- Branch `feat|fix|chore|docs|refactor|test|build/<slug>` from fresh main; worktree-isolated;
  `git submodule update --init --depth 1` in fresh worktrees before vendor reads.
  Slug is lowercase kebab-case, 2–5 words. CI also accepts `cursor/<slug>` and skips `dependabot/`.
  Product lanes use `feat/<domain>-<layer>`. One domain per branch.
- ALL git/file ops inside your own worktree path — never the repo root checkout.
- Atomic Conventional Commits; checkpoint only after `make check` green
  (`source "$HOME/.cargo/env"` first). Never commit to main; never force-push;
  **never push a lane branch to origin** (only the integrator pushes main);
  **never switch the root checkout off main** (a worktree holds the lane branch).
  Merges happen only via the integrator's ff-only merge train. (D2/S3 retro:
  an agent switched root HEAD and pushed an empty lane branch — both forbidden.)
- A PR may merge only when the branch-policy job passed, the gates for that tree
  are green on the current head (`make check` on the Mac, `make check-linux` on
  Linux, `make test-db` and `scripts/server-smoke.sh` for `crates/dokk-server`),
  the full pull-request CI set is green, and the branch fast-forwards onto `main`.
  A commit push runs the checks for that commit's paths. A tag runs `release.yml` only.
  A skipped Apple job is not a Swift gate. A red, cancelled, or running gate
  blocks the merge. Re-gate after a conflict or content change. A pure rebase
  with the same patch-id and a green gate at the new head may keep the previous
  verdict. The operator approves that merge and push; one approval covers only
  the merges it named. LLM review is not required unless the operator asks.
- Keep the tree clean: `git status --porcelain` is empty before a checkpoint,
  `make release`, or `make release-tag`. Untracked leftovers count. After merge,
  remove the worktree and delete the local branch.
- Do not push a new commit while the CI run you need is still going; a new push
  cancels that PR run. Do not tag while a full CI run holds the Linux runners.
  Do not mix `.github/`, `Makefile`, or `scripts/` changes into a product lane;
  those paths run every CI job.
- Builds go through `scripts/gate.sh <cmd>` (machine-wide lock) when other
  lanes are running. clippy pedantic `-D warnings`; `unsafe_code` denied.
- **Deterministic gates (TD-2, in `make check`):** citation validator,
  wire-test coverage (R4: implemented ⇒ tested), comment-density ratchet
  (new files ≤0.30; existing files hold baseline — TD-1), realtime rule-2/3
  checks, swift-format lint, shellcheck. **Phase R gates:** file-length
  ratchet, module-dep direction, UI atomicity, scaffolder self-test
  (`--diff main` scopes the ratchets to a lane). Lane-scoped:
  `check-frozen-files.py --base main --domain <d>` (R1/R2);
  `check-refactor-preservation.py --pairs old=new` proves refactor code
  identity. **The deterministic gate bundle is the merge bar (2026-12-24); no
  mandatory LLM review.** Never re-derive a gate decision by eye. Pure-replay
  rebases (patch-id `--stable` equality + green gates) carry the bar without
  re-checking. If the operator requests LLM review: haiku for mechanical
  verification, sonnet for judgment — never inherit opus.
- **Server lanes (`crates/dokk-server`)** own `src/<domain>/**` + `src/store/<domain>.rs`
  + `src/infra/<domain>_{pg,mocks}.rs` + `docs/api/domains/<domain>.json`. Every server
  lane ships **flow integration tests** (multi-step happy path + replay/expiry/ownership
  negatives) against mock stores via `tower::ServiceExt::oneshot`, plus PG-gated store
  tests (`require_db!`). **Checkpoint gate: server lanes run `make test-db`** (PG suite
  against db-up) — `make check` alone skips PG tests, so it cannot be the bar for
  dokk-server changes (P0.3; Linux CI `server-db`/`migrations` jobs are the remote enforcement).
  Frozen integrator-only: `app.rs`, `main.rs`, `config.rs`,
  `lib.rs`, all `mod.rs`, `Cargo.toml`, Makefile, ci.yml, `scripts/**`. The Wave A
  foundation lane is an integrator-delegate exception (may wire frozen crate files).
- `make contract-check` validates domain slices only; the aggregate is
  integrator-generated on main (R3). Never Read files >256KB whole — jq the
  contract slices. Never `git checkout` a lane branch in the root checkout
  (a worktree holds it) — diff/show against the ref.
- Wave workflows record verdicts via `scripts/wave-journal.py` (git common
  dir, survives session restarts); restart recovery reads the journal first.

## Phase R architecture rules (binding 2026-12-23; `docs/plans/phase-r-architecture.md`)

- **Layers inside `dokk-client`:** domain (DAG `chats`, wire/event types,
  `error`) ← application (`client`, `resources`) ← infrastructure
  (`transport`, `auth`, `socketio`, `mock`). Inner never imports outer;
  `lib.rs`/`mod.rs` are composition-root wiring (exempt). The layer map lives
  in `check-module-deps.py`; the integrator extends it at wiring time.
- **File-length caps:** Rust prod 400 / Rust tests 500 / Swift views 200 /
  Swift other 300; generated exempt. Over-cap files are grandfathered at
  their committed baseline and may not grow; under-cap files are governed by
  the cap. Integrator runs `check-file-length.py --update-baseline` after
  each split.
- **Atomic Swift UI:** one public `View`/`Observable` component per file
  (private helpers fine); shared atoms/molecules/organisms under
  `apple/Shared/UI/`; view models stay thin and fake-testable.
- **New domains arrive via `scripts/scaffold-domain.py`:** R6 stubs across
  all five layers, contract slice cited but never invented; the integrator
  wires the frozen `mod.rs`/`lib.rs`/`main.rs` from its printed checklist.
- **Phase R lanes are `refactor/<slug>`, refactor-only:** move code, preserve
  public APIs via re-exports, tests keep names/assertions; no features, no
  P4 fixes, no FFI catch-up, no chat-stack merge. Lane ownership is the
  integrator's prompt allow-set; every new path goes in
  `check-frozen-files.py --allow`. A lane extracting into an **unwired
  module** (new file undeclared in frozen `lib.rs`/`mod.rs`, so not compiled
  by the lane gate) must still `cargo fmt`/`clippy` the new files directly;
  the integrator wiring commit is always followed by a full re-gate (retro
  F2: lane 5 `client.rs` skipped fmt/clippy until wiring exposed them).
