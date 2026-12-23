---
description: J2–J5 lane-runner — port one domain layer (owui|ffi|cli|ui) behind existing seams
---

# /port-domain <domain> <layer>

Run one domain lane (plan §5.2 pipeline: J9→J1→J2→J6→J3→[J4‖J5]→J7).

**Setup:** worktree-isolated branch `feat/<domain>-<layer>` from fresh main;
`git submodule update --init --depth 1`; ALL git/file ops inside your worktree.
Read `docs/agents/_invariants.md` + your crate's `AGENTS.md` + the domain pack
`docs/agents/<domain>.md` if present. Context is pulled, not pushed — no repo tours.

**Layer jobs:**
- `owui` (J2): contract slice first (R3), then `resources/<domain>.rs` +
  MockTransport wire-shape tests per endpoint (R4). Exemplars:
  `resources/chats.rs`, `resources/completions.rs`. Gate: `cargo test -p dokk-owui`.
- `ffi` (J3): flat records pre-declared in `docs/agents/_records.md` (R5);
  `ffi/<domain>.rs`; stubs return `DokkError::Unimplemented{hint}` (R6).
  Gate: `cargo check -p dokk-core` + bindgen smoke.
- `cli` (J4): `cmd/<domain>.rs` following `cmd/chats.rs`; auth via `src/client.rs`
  seam only. Gate: `cargo test -p dokk-cli`.
- `ui` (J5): `apple/Shared/Features/<D>/`; DokkTheme tokens only; P4 checklist
  (loading/empty/error states, cancel, keyboard, a11y). Gate: `swift build` +
  `swift test` + token grep.

**Stop conditions:** frozen-file need (R2) → message integrator, never edit.
Two gate failures on the same cause → stop and report, never blind retry.
Builds via `scripts/gate.sh <cmd>` when other lanes are active.
Checkpoint: atomic Conventional Commits after `make check` green. No merge, no
push — hand to integrator with a summary: files, gates, findings.