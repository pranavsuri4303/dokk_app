---
name: dokk-port-domain
description: Run one domain lane (client|ffi|cli|ui|server) behind existing seams — contract slice first, R6 stubs, tests, and deterministic gates. Use to port or fill in a domain layer.
---

# Port domain <domain> <layer>

Run one domain lane (plan §5.2 pipeline: J9→J1→J2→J6→J3→[J4‖J5]→J7).

**Setup:** worktree-isolated branch `feat/<domain>-<layer>` from fresh main;
`git submodule update --init --depth 1`; ALL git/file ops inside your worktree
(absolute paths; cd back every Bash call). Read `docs/agents/_invariants.md` +
your crate's `AGENTS.md` + the pre-cut pack `docs/agents/<domain>.md` + contract
slice `docs/api/domains/<domain>.json`. Context is pulled, not pushed — no repo
tours. **Read a file before Write/Edit.**

**Layer jobs:**
- `client` (J2): contract slice first (R3), then `resources/<domain>.rs` +
  MockTransport wire-shape tests per endpoint (R4). Exemplars:
  `resources/chats.rs`, `resources/completions.rs`. Gate: `cargo test -p dokk-client`.
- `ffi` (J3): flat records pre-declared in `docs/agents/_records.md` (R5);
  `ffi/<domain>.rs`; stubs return `DokkError::Unimplemented{hint}` (R6).
  Gate: `cargo check -p dokk-core` + bindgen smoke.
- `cli` (J4): `cmd/<domain>.rs` following `cmd/chats.rs`; auth via `src/client.rs`
  seam only. Gate: `cargo test -p dokk-cli`.
- `ui` (J5): `apple/Shared/Features/<D>/` + atomic `Shared/Components/{Atoms,Molecules,Organisms}`;
  DokkTheme tokens only; P4 checklist (loading/empty/error states, cancel, keyboard, a11y).
  Fresh worktree: run `make ffi` FIRST (UniFFI `Shared/Bindings/` are gitignored/generated;
  `DokkShared` depends on `DokkCore`). Gate: `swift build` + `swift test` + `make swift-lint` + token grep.
- `server`: `crates/dokk-server/src/<domain>/{routes,types}.rs` +
  `src/store/<domain>.rs` + `src/infra/<domain>_{pg,mocks}.rs`; contract slice
  first (R3). **Flow integration tests mandatory** (multi-step happy path +
  replay/expiry/ownership negatives) via `tower::ServiceExt::oneshot` against
  `build_router` with mock stores, plus PG-gated store tests (`require_db!`).
  Frozen crate files (`app.rs`/`main.rs`/`config.rs`/`mod.rs`) → escalate to
  integrator. Gate: `cargo test -p dokk-server` + `make check` + `server-smoke.sh`.

**Merge bar is deterministic (2026-12-24):** gates + flow tests + smoke. No
mandatory LLM review (J7 runs only on operator request). Architecture-level
decisions → STOP and escalate to the operator, never symptom-patch.

**Gates (TD-2 landed — `make check` runs them):** citation validator, wire-test
coverage (every implemented endpoint needs a wire test), comment-density
ratchet (**new files ≤0.30 comment ratio**; existing files may not exceed their
baseline — lean comments, why over what), realtime checks, swift-format,
shellcheck. `make contract-check` validates domain slices only; the aggregate
is integrator-generated on main (R3) — never regenerate it in a lane.
Test output: nextest prints per-test lines — read the final Summary, don't
dump the full log into your context.

**Stop conditions:** frozen-file need (R2) → message integrator, never edit
(`scripts/check-frozen-files.py --base main --domain <d>` proves ownership).
Two gate failures on the same cause → stop and report, never blind retry.
Builds via `scripts/gate.sh <cmd>` when other lanes are active.
**Git discipline (D2/S3/Wave-A retro):** ALL git ops inside your own worktree
(absolute `git -C <worktree>`); NEVER run git against the root checkout, never
switch root off main, never push (incl. empty branches). If you touched root,
disclose it. Checkpoint: atomic Conventional Commits after `make check` green;
commit/merge/push approval stays with the operator via the integrator
(`docs/agents/_playbook.md` checkpoint rule). No merge, no push — hand to
integrator with a summary: files, gates, findings.

**Under a wave workflow:** record your result durably before returning —
`python3 scripts/wave-journal.py put <wave> '<lane>:impl' --file <json>`
(restart idempotency; the next run skips recorded stages).
