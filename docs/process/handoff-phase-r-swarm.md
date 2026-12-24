# Handoff prompt — Phase R swarm (R2–R4) + close (R5)

Copy everything below the line into the receiving agent. Supersedes
`docs/process/handoff-phase-r.md` for execution state; that doc's safety
rules and traps still bind and are summarized here.

---

You are the **integrator** for Phase R of Dokk at
`/Users/pranav/Developer/dokk_app` (GitHub `pranavsuri4303/dokk_app`).
R1 (gates) is done; you are executing the R2–R4 split swarm and R5 close.
Phase R is **refactor-only: no behavior change**. Do not build the owned
server, migrate data, or ship the web app.

## Read first

- `CLAUDE.md`
- `docs/plans/phase-r-architecture.md` (binding plan)
- `docs/plans/scope-2026-12-23-full-stack.md` (approved scope, caps)
- `docs/plans/architecture-analysis-2026-12-23.md` (split map, findings A1–A12)
- `docs/agents/_invariants.md` (P1–P7, R1–R9, Phase R rules)
- `docs/process/handoff-fullstack-grok.md` (safety, traps)

## State at handoff (verify before launching anything)

- R1 merged to `main`: branch `refactor/phase-r-gates`, commits
  `bb74947..432ea0c` + this handoff commit. Reviewer **APPROVE**
  2026-12-23, zero blocking findings. Verify: `git log main --oneline`
  shows the gate commits; root checkout is **on main**, clean;
  `make check` green (16 gates incl. the four Phase R gates).
- Gates live: file-length ratchet (22 grandfathered files,
  `scripts/file-length-baseline.json`), module-deps (1 baselined edge:
  `realtime.rs → crate::auth` for `SessionTokens`), UI atomicity
  (`ChatListView.swift` = 2 public components), scaffolder self-test.
- Vendor submodule pinned `dd63cdd5`; init in fresh worktrees only if
  needed (citations gate skips without vendor; refactor lanes don't
  change wire shapes).
- Disk: ~21 GiB free at handoff. `scripts/gate.sh` serializes builds
  machine-wide and shares `CARGO_TARGET_DIR` (main `target/`). Check
  `df -k` before the wave; gate.sh aborts <2 GiB, warns <5 GiB.

## User directives (2026-12-23, binding)

1. **ControllerStreamSource: root-cause fix, clean architecture / SOLID.**
   The user rejected the folder workaround (`Shared/Bridge/`). The defect
   is the view-model constructing its own infrastructure adapter
   (`ChatStreamModel.swift:95`). Fix by dependency inversion:
   - Move `ControllerStreamSource` + `InternalStreamListener` to
     `apple/Bridge/` (DokkBridge target — infrastructure adapter).
   - `ChatStreamModel` (Shared) stops constructing the adapter: keep
     `init(streamSource:)` (tests), add `init(controller:streamSource:)`
     (both injected; controller stays for REST — FFI product object, P2-ok),
     remove `init(controller:)` from Shared.
   - Bridge-side `extension ChatStreamModel { convenience init(controller:) }`
     constructs the adapter and delegates to the injected init.
   - Move `StreamingChatView` (the construction site, currently private in
     `ChatListView.swift`) to `apple/Bridge/`; inject the streaming
     destination into `ChatListView` from the app composition roots
     (additive API; both `DokkMacView`/`DokkiOSView` already import
     DokkBridge and pass `streamingController`). Routing behavior
     identical: controller present → stream stack; absent → legacy
     `MessageListView`.
   - No new DI framework — constructor/closure injection only (A10, P7).
   - Tests keep `ScriptedStreamSource` via `init(streamSource:)` unchanged;
     `swift build` + `swift test` green; `Package.swift` untouched.
   The lane designs the exact injection shape; reviewer judges; escalate
   if it cannot be done without observable behavior change.
2. Fresh-context handoff before the swarm (this doc).

## Execution — do not reorder

### 1. Verify R1 on main (above). No splits before that.

### 2. Swarm: 8 worktree-isolated lanes, parallel (ownership disjoint)

Orchestrate with the **Agent tool** (`isolation: "worktree"`), NOT
`scripts/workflows/wave-runner.js` as-is — that script is port-lane
specific (`feat/` prefix, port packs, J6 vendor-wire verify). Reuse its
**pattern**: implement → deterministic gates → judgment verify → review,
with `scripts/gate.sh` for builds and `scripts/wave-journal.py` for durable
verdicts (wave name `phase-r`; keys `<lane>:impl`, `<lane>:gates:<sha>`,
`<lane>:review:<sha>`). Agent types: `rust-core`, `mac-tools`,
`swift-apple`, `reviewer`. Pass explicit model tiers (lane workers:
sonnet; gate runners: haiku; reviewer: sonnet). Never Read a local_agent
`.output` file (context overflow).

**Split pattern (all Rust lanes):** child-directory modules. The parent
file (lane-owned) stays the module root: `mod` declarations + `pub use`
re-exports; children live in the parent-named directory
(`auth.rs` + `auth/types.rs` — Rust 2018 resolves children of a non-mod-rs
parent there). This needs **zero frozen-file edits** — `lib.rs`/`mod.rs`
keep resolving the parent. Public API preserved: every previously-reachable
pub item stays reachable at the same path. Move code, never rewrite logic.
The only exception is the `client.rs` extraction (lane 5) — `lib.rs` is
frozen; integrator wires at merge.

**Test extraction (R2, commit before the production split):** move
`#[cfg(test)]` bodies into child test modules under the parent directory
(`auth/tests.rs` or `auth/tests/<topic>.rs`, each ≤500 lines) or
`tests/*.rs` integration files when only public API is used. Keep every
test name and assertion. Child test modules reach parent-private items
via `super::`/`crate::` paths.

| # | Branch | Agent | Source (lines) → targets |
|---|---|---|---|
| 1 | `refactor/owui-auth-split` | rust-core | `auth.rs` 1961 (prod 1092/tests 869) → `auth/{types,pkce,endpoints,refresh,loopback}.rs` + tests. `OnceLock` refresh gate moves as-is (A10). |
| 2 | `refactor/owui-socketio-split` | rust-core | `socketio.rs` 1624 (932/692) → `socketio/{payloads,token_store,sequence,decode,native,client}.rs` + tests. Native engine keeps `#[cfg(not(target_arch = "wasm32"))]` (R7). |
| 3 | `refactor/owui-transport-split` | rust-core | `transport.rs` 1167 (765/402) → `transport/{types,trait,encoding,http,path}.rs`; `mock.rs` 689 → `mock/{routing,guard,transport}.rs` + tests. `validate_uuid` stays in `transport/path.rs` (cross-domain move is later). Transport trait stays object-safe/WASM-ready. |
| 4 | `refactor/owui-resource-split` | rust-core | `resources/folders.rs` 1314 (713/601), `resources/chats.rs` 1140 (504/636), `resources/models.rs` 570 → `{types,client}` children + tests. `resources/mod.rs` untouched. Wire-shape tests keep names/assertions (R4). |
| 5 | `refactor/owui-client-split` | rust-core | `completions.rs` 1047 (559/488) → `completions/{types,sse_parser,stream}.rs`; `realtime.rs` 618 → `realtime/{envelope,events,trait}.rs`; `client.rs` + `client/accessors.rs` from `lib.rs` OwuiClient (~465 prod, each ≤400) + lib tests → `tests/client_wire.rs`. **lib.rs frozen**: land new files (undeclared ⇒ not compiled ⇒ gates green), print exact wiring; integrator wires at merge. |
| 6 | `refactor/core-ffi-split` | rust-core | `ffi/session.rs` 766, `ffi/realtime.rs` 572 → `session/`, `realtime/` children + tests. `ffi/mod.rs` untouched. `DokkSessionStore` seam extended, not replaced; side tables move as-is (A10). Gate incl. `make ffi` + `swift build`/`swift test`. |
| 7 | `refactor/local-git-split` | mac-tools | `dokk-local/src/git.rs` 584 → `git/{types,browser,internal}.rs` + tests. `lib.rs` untouched. |
| 8 | `refactor/apple-atomic-ui` | swift-apple | R4: shared `ChatBubbleMolecule`/`ChatComposerMolecule` (preserve each stack's current appearance), `ChatListView.swift` one type per file, `Shared/UI/{Atoms,Molecules,Organisms}`, thin `ChatStreamModel` ≤300, **plus the root-cause DIP fix above**. Dual-stack routing and dead `.failed` UI unchanged. |

Give each worker: worktree path, branch (`refactor/<slug>` — rename the
auto-created branch), ownership globs, **allow-set naming every new path**
(`check-frozen-files.py --base main --allow '<glob>'…` — quote patterns),
refactor-only mandate, source→target map, caps (Rust prod 400 / tests 500;
Swift views 200 / other 300; comment density ≤0.30 new files), lean-comment
style, and the stop-for-integrator rule for frozen files.

Per-lane gate bundle: `scripts/gate.sh make check`;
`check-frozen-files.py --base main --allow …`; owui lanes also
`scripts/gate.sh cargo check -p dokk-owui --target wasm32-unknown-unknown`;
ffi/UI lanes also `make ffi` + `swift build` + `swift test` (in `apple/`).
Reviewer (`reviewer` agent, judgment-only after gates) per lane.

**Not split (grandfathered, scheduled later):** top-level `chats.rs` 477
(only if prod >400 after test extraction — check, don't assume),
`cmd/verify.rs` 410, `config.rs` 405, `ffi/auths.rs` 409, R6 stub files,
`ChatListModel.swift` 296 (already under cap).

### 3. Merge train — one lane at a time, ff-only

Per lane, in order: rebase lane onto current main **in its worktree**
(never checkout lane branches in the root checkout) → integrator adds ONE
commit on the lane branch: `check-file-length.py --update-baseline` +
`check-ui-atomicity.py --update-baseline` (if UI) + extend the LAYERS map
in `check-module-deps.py` for the new child modules (domain types →
domain, client/use-cases → application, engines/adapters → infrastructure)
+ `check-module-deps.py --update-baseline` → `make check` green → reviewer
APPROVE on the rebased head → `git merge --ff-only` into main → **user
pushes** (print exact `gh`/`git push` commands; NEVER run `gh` — 1Password
TTY). Lane 5 additionally needs the integrator `lib.rs` wiring commit
(remove inline OwuiClient + tests, add `mod client; pub use
client::OwuiClient;`) before gates. Baseline/map commits ride the lane
branch — **never commit directly to main**.

The `realtime.rs → crate::auth` baselined edge persists after the auth
split (textual scan sees the re-export path `crate::auth::SessionTokens`);
it is a known approximation, documented in R5 — do not chase it.

### 4. Close R5

- `docs/architecture.md`: layers, seams, module map, dependency rules,
  UI taxonomy, known checker approximations.
- Tighten baselines (`--update-baseline` after the last split).
- All gates green + `swift test` + WASM check.
- Owned-server handoff (`docs/process/handoff-owned-server.md`): state,
  module map the server can import, inventory pointers
  (`docs/infra-inventory.md`), first ops task (dated DB copy incl.
  WAL/SHM), approvals still required. **Do not start Step 3.**

## Hard rules (unchanged)

- Five contract rules govern API shapes; P2 wire types never cross
  UniFFI/SwiftUI; extend `Transport`/`RealtimeTransport`/`DokkSessionStore`;
  CLI depends on `dokk-owui` not UniFFI; `DokkChat`/`DokkMessage` are FFI
  records.
- Do NOT fix `ChatListModel.load()` swallowing errors (A9); do NOT wire
  `ffi/folders.rs` (A8); no FFI catch-up, no P4 fixes, no chat-stack merge,
  no new crates, no vendor edits.
- Never commit to main; Conventional Commits; checkpoint only after
  `make check`; `source "$HOME/.cargo/env"` every shell call;
  `~/.zshenv` + `~/.config/git/config` read-only; zero secrets; no
  rocket-server mutation; frozen files need explicit user OK with a
  printed diff summary (R1 batch already approved; later `lib.rs` wiring
  commits are pre-authorized by the plan but still print the diff).
- Findings propagate same-day into `_invariants.md` / packs / plan.

## Known traps (paid for in production)

New-chat deltas socket.io-only (UC-9); `session_id` = live socket sid,
never fabricated; `sk-` keys REST-only; message SECONDS / chat
MILLISECONDS / pin NANOSECONDS; unknown chat ⇒ 401; DEBUG-sim
`FileSessionStore` behind the seam; Swift callbacks off-main ⇒
`@MainActor`, never block main on async FFI; cancel subscriptions
off-lock.

## R1 reviewer non-blocking observations (fix only if a lane trips them)

Nested block comments not handled by the file-length/atomicity comment
strippers (module-deps handles them); `#[cfg(test)]` on struct fields /
match arms not fully stripped; scaffolder keyword list omits some Rust
2024 reserved words. Zero hits in today's tree.

## Stop and ask

Scope/plan questions; any frozen-file edit beyond the approved batch;
a split that cannot preserve public API without behavior change; gate
failure needing a behavior change; each lane's merge/push (print commands).
