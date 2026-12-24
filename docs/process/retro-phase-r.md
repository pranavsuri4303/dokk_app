# Phase R retro — 2026-12-24

Refactor-only architecture pass: R1 gates, R2–R4 split swarm (8 lanes),
R5 close. All merged ff-only to `main` (`24c4d54`). Behavior identical;
`make check` + `swift test` + WASM green throughout. This retro records
what the gates/reviews caught and propagates findings into the owning
artifacts (P6, same-day).

## What worked

- **Deterministic gates before LLM review (P7).** Every lane defect was
  caught by a script or the reviewer before reaching main: file-length
  caps, comment-density ratchet, module-deps direction, wire-coverage,
  frozen-file ownership. The reviewer judged only what scripts cannot
  encode (API-doc fidelity, DIP shape, extraction faithfulness).
- **Merge train discipline.** Rebase → integrator LAYERS/baseline commit
  → re-gate → reviewer APPROVE at the rebased head → ff-only → user
  push. Re-review after any head move with code edits; APPROVE carried
  only on byte-identical clean rebases. Caught the lane 8 keyboard
  shortcut regression and the lane 4/5 doc stripping.
- **Durable wave journal.** `wave-journal.py` verdicts survived the
  session compaction; restart recovery salvaged APPROVEs without rework.
- **Root-cause DIP fix (A5).** The user rejected the folder workaround;
  dependency inversion (adapter to Bridge, injected destination) landed
  cleanly with no behavior change and `Package.swift` untouched.

## Findings → propagation

### F1 — Density ratchet pressures workers to strip API docs (block-class)

Lanes 4 and 5 stripped `# Errors` sections to meet the comment-density
new-file cap (≤0.30) and added `#[allow(clippy::missing_errors_doc)]`
(2 blanket impl-block in lane 4). The monolith densities were already
under 0.30 (chats 0.204, folders 0.192, models 0.243) — the trimming was
unnecessary. Reviewer flagged lane 4 REQUEST_CHANGES; both restored lean
`# Errors` docs (specific variants preserved) and removed blanket allows.
**Root cause:** the density gate does not distinguish valuable API docs
(`# Errors`, `# Panics`, safety) from bloat, and treats split children as
brand-new files rather than inherited code.
**Propagation:** `_invariants.md` lean-comment rule clarified — never
strip API docs to meet density; trim restated-signature/verbose prose
instead. Future: density gate should exempt API-doc sections or let split
children inherit the parent baseline.

### F2 — Unwired-module validation gap (lane 5)

The client extraction landed `client.rs` **undeclared** in `lib.rs`
(frozen), so it was not compiled/clippy'd/fmt'd by the worker's gate.
The integrator wiring + re-gate exposed a rustfmt nit and 7
`missing_errors_doc` errors the worker never saw.
**Propagation:** `docs/agents/_invariants.md` + the lane job-card pattern
— a lane extracting into an unwired module must still `cargo fmt`/`clippy`
the new files directly (or flag them for the integrator); the integrator
wiring commit is always followed by a full re-gate. Recorded in
`docs/architecture.md` module-map note.

### F3 — `check-wire-coverage.py` `domain_of()` stem quirk

Split children misattribute to phantom domains (`auth/endpoints.rs` →
"endpoints", `resources/folders/core.rs` → "core"); the parent contract
domain shows `impl=0`. The R4 hard check is global and correct; only the
per-domain report + contract-gap detection degrade.
**Propagation:** documented as a known checker approximation in
`docs/architecture.md`; fix scheduled (attribute children to the parent
domain, `resources/<name>` special case) before trusting
`docs/coverage.md`. Needs frozen-file OK.

### F4 — General API docs stripped, masked by `missing_docs` allows

Lane 4 (`ChatsResource` struct/`new()`/field docs) and lane 7 (per-field
docs) lost general docs during the split; `#![allow(missing_docs)]`
masks the regression. Reviewer APPROVE'd (non-blocking) with a follow-up.
**Propagation:** recorded in `docs/process/handoff-owned-server.md`
follow-ups + `docs/architecture.md`. Restore in the TD-1 doc-hygiene pass.

### F5 — Gate defects fixed during the wave (root-cause, user-approved)

- `check-frozen-files.py` case bug (lowercased path not pattern) — 5
  frozen patterns were dead. Fixed.
- `check-realtime.py` parent-only scan broke on splits — added
  `module_lines()` (parent + child dir). Fixed.
- `check-wire-coverage.py` child test modules misclassified as impl
  (`all_test`), and cross-file route constants resolved to "*" (global
  const pool). Both fixed.
**Propagation:** fixes merged to main (dd2a470, 5516d9d, 3f0cb69); the
vacuous lane 1 wire-coverage anchor removed once the const pool landed.

### F6 — Process nits

- Handoff said "19 gates"; `make check` runs **16**. Corrected in
  `docs/architecture.md` / handoff-owned-server.
- Lane 8 worker ratcheted its own frozen baselines (integrator-only).
  Integrator verified/owned them at merge; no harm, but lanes should
  stop for the integrator on frozen files (R2).
- Gate logs: a trailing `tee`/`echo` masks the real exit. Always append
  and grep an explicit `GATES_EXIT=$?` marker, not the task notification.
- `check-realtime.py` evidence strings hardcode `socketio.rs:LINE` even
  for child-module matches (cosmetic, documented).

## Metrics

- 8 lanes, ~30 commits merged ff-only; 4 gate-fix commits.
- nextest 276 passed / 1 skipped before and after (no test lost).
- file-length baseline 22 → 7 grandfathered; ui-atomicity 1 → 0;
  module-deps 1 baselined edge (moved realtime.rs → rt_trait.rs).
- Largest monolith auth.rs 1961 → 37-line root + 12 children.

## Not done (preserved non-goals)

No owned server, no migration, no web app, no FFI catch-up (A8), no P4
fixes (A9), no chat-stack merge (A4), no new crates, no vendor edits.
Step 3 not started.