# Handoff prompt — Phase R architecture refactor

Copy everything below the line into the receiving agent.

---

You are implementing **Phase R** of Dokk at `/Users/pranav/Developer/dokk_app`
(GitHub `pranavsuri4303/dokk_app`). Phase R is an architecture refactor
with **no behavior change**. You do not build the owned server, migrate
data, or ship the web app.

## Read first

- `CLAUDE.md`
- `docs/plans/scope-2026-12-23-full-stack.md` (must be approved/merged;
  if still proposed, stop and ask)
- `docs/plans/architecture-analysis-2026-12-23.md`
- `docs/plans/phase-r-architecture.md` (binding execution plan)
- `docs/infra-inventory.md`
- `docs/legal.md`
- `docs/agents/_invariants.md`
- `docs/process/handoff-fullstack-grok.md` (safety, traps, process)

If the scope or Phase R plan is not user-approved, do not edit code.

## Authority and safety

- Never commit to `main`. Branches: `refactor/<kebab-slug>`.
- Conventional Commits, atomic, checkpoint only after `make check`.
- `source "$HOME/.cargo/env"` every shell call.
- `~/.zshenv` and `~/.config/git/config` are read-only.
- Never run `gh` (1Password TTY). Print commands for the user.
- Zero secrets in repo/logs/fixtures.
- Do not SSH-mutate rocket-server. Phase R is local repo work.
- Frozen files (`lib.rs`/`mod.rs`, `Cargo.toml`s, `Cargo.lock`,
  `Package.swift`, `DokkBridge.swift`, `tokens.json`,
  `openapi-subset.json`, `Makefile`, `ci.yml`, `scripts/**`) need an
  explicit user OK. Print the diff summary and ask. No silent edits.
- `vendor/open-webui` is read-only. Submodule pin
  `dd63cdd5ee1124ca10ac73bdea8fae7744dc5be5`. Run
  `git submodule update --init --depth 1` in fresh worktrees.

## What “done” means

Phase R ends only when:

1. File-length ratchet, module-dep checker, UI atomicity checker, and
   domain scaffolder are in `make check` + CI
2. God files listed in the Phase R plan are split; tests extracted
3. Swift UI is one component per file with shared bubble/composer
   molecules; dual chat stacks still both work
4. `docs/architecture.md` exists
5. All gates green; file-length baseline tightened
6. Handoff written for the owned-server phase

## Execution (do not reorder)

### 0. Confirm approvals

Ask the user to confirm scope + Phase R plan if `main` does not yet
contain the merged docs. Confirm the R1 frozen-file batch before
touching Makefile/scripts/CI.

### 1. Integrator lands R1 gates on `refactor/phase-r-gates`

Copy the comment-density ratchet pattern
(`scripts/check-comment-density.py`, `--update-baseline`).

Create:

- `scripts/check-file-length.py` + `scripts/file-length-baseline.json`
- `scripts/check-module-deps.py`
- `scripts/check-ui-atomicity.py`
- `scripts/scaffold-domain.py`

Wire into Makefile + CI. Update `_invariants.md`. `make check` green.
Reviewer pass. User merges.

Do not start splits before R1 is on `main`.

### 2. Launch a swarm for R2–R4

Use worktree-isolated lanes. Prefer the existing wave machinery
(`scripts/gate.sh`, `scripts/wave-journal.py`, wave-runner pattern:
implement → deterministic gates → judgment verify → reviewer).

Launch **parallel** lanes only when file ownership does not overlap.
Suggested lanes (see plan table):

- `rust-core`: auth, socketio, transport+mock, resources,
  completions+realtime+client, FFI session+realtime
- `mac-tools`: `dokk-local` git split
- `swift-apple`: atomic UI
- `reviewer`: each lane after gates

Each lane:

- Reads the analysis split map
- Moves code; does not rewrite logic
- Keeps public APIs via re-exports
- Adds no features, no P4 fixes, no FFI catch-up
- Lists every new path in the frozen-file `allow` set
- Stops and messages the integrator for `mod.rs`/`lib.rs` wiring

Integrator merges **one lane at a time**, ff-only, after
`make check` + reviewer APPROVE. After each split, run the file-length
`--update-baseline`.

### 3. Close R5

Write `docs/architecture.md`. Tighten baselines. Write the owned-server
handoff. Do not start Step 3.

## Hard rules

- Five contract rules still govern client ↔ server API shapes
- P2: `dokk-owui` wire types never cross UniFFI / SwiftUI
- Extend `Transport`, `RealtimeTransport`, `DokkSessionStore` — no
  parallel mechanisms
- CLI keeps depending on `dokk-owui`, not UniFFI
- `DokkChat`/`DokkMessage` in Swift are FFI records, not wire types
- Phase R does not fix `ChatListModel.load()` swallowing errors
- Phase R does not wire `ffi/folders.rs` even though owui folders works
- Findings propagate the same day into `_invariants.md` / packs / plan

## Known traps

- New-chat deltas are socket.io only (UC-9) — do not “fix” in Phase R
- `session_id` is the live socket sid; never fabricate
- `sk-` keys: REST only
- Message timestamps seconds; chat milliseconds; pins nanoseconds
- DEBUG-sim `FileSessionStore` stays behind the session seam
- Swift callbacks off-main → `@MainActor`; never block main on async FFI

## Subagent / swarm instructions

You are the integrator. Use subagents; do not do every split yourself.

- Explore only when a lane needs a fresh line map
- `rust-core` for `crates/dokk-owui`, `dokk-core`, `dokk-cli`
- `mac-tools` for `crates/dokk-local`
- `swift-apple` for `apple/**`
- `reviewer` after each lane (APPROVE / REQUEST_CHANGES)
- Do not use best-of-n unless a split fails twice

Give each worker: worktree path, branch, ownership globs, allow-set of
new files, “refactor-only”, and the exact source file + target modules.

## Stop and ask

- Scope/plan not approved
- Any frozen-file edit
- A split that cannot preserve public API without behavior change
- Gate failure you cannot fix without changing behavior
- User merge of each lane (print `gh` / merge commands; do not run `gh`)
