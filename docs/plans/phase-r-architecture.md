# Phase R — architecture refactor plan

Status: **approved by the user 2026-12-23**. Binding on merge to `main`
with `docs/plans/scope-2026-12-23-full-stack.md`.
Analysis: `docs/plans/architecture-analysis-2026-12-23.md`.

Phase R is **refactor-only**. Gates first. One atomic commit per split.
Tests green before and after. Frozen-file edits need an explicit user OK
with a printed diff summary.

## Goals

1. Land deterministic architecture gates and a domain scaffolder.
2. Split monoliths along existing seams; pull tests out of production files.
3. Make layer direction checkable (inner never imports outer).
4. Atomic SwiftUI: one component per file, shared molecules, thin models.
5. Write `docs/architecture.md` and a handoff. No behavior change.

## Non-goals

Owned server, migration, web app, FFI catch-up, P4 bugfixes, chat-stack
merge, new crates, vendor edits, production deploys.

## Caps (from the scope proposal)

| Kind | New-file cap |
|---|---|
| Rust production module | 400 |
| Rust test module | 500 |
| SwiftUI view | 200 |
| Swift view model | 300 |
| Swift other | 300 |
| Generated | exempt |

Existing over-cap files are grandfathered at today’s `wc -l` until a
split lowers them. `--update-baseline` after each split, same as comment
density.

## Layer rule (checker)

Inside `dokk-owui` after the split:

| Layer | Modules |
|---|---|
| Domain | `chats` (DAG), wire types, `completions` types, `realtime` events, `error` |
| Application | `client` (`OwuiClient` use-cases) |
| Infrastructure | `transport`, `auth` loopback/HTTP/refresh, `socketio` engine, `mock` |
| Presentation | not in this crate |

`dokk-core` may import `dokk-owui`. `dokk-cli` may import `dokk-owui`.
Swift imports UniFFI records only. Domain modules must not import
`transport::HttpTransport`, `socketio` native engine, or reqwest.

The checker is a stdlib Python import/path scan, not a new Rust crate.

## Wave order

Merges are ff-only, one at a time. Parallel worktrees are allowed only
when ownership sets do not overlap. `lib.rs` / `mod.rs` wiring is
integrator-only after the lane lands the new files.

### R0 — Approvals

- User approves full-stack scope + this Phase R plan
- Docs merge to `main` (user runs printed `gh` commands)
- User OKs the frozen-file batch for gates (Makefile, `scripts/**`, CI,
  `_invariants.md`)

### R1 — Gates and scaffolder (integrator)

Land, in order, each as its own commit after `make check`:

1. `scripts/check-file-length.py` + `scripts/file-length-baseline.json`
2. `scripts/check-module-deps.py` (layer rules; start permissive on
   today’s mixed files, fail on new violations)
3. `scripts/check-ui-atomicity.py` (one public `View`/`Observable` type
   per Swift UI file; generated excluded)
4. `scripts/scaffold-domain.py` (slice → owui resource stub + test stub
   → FFI stub → CLI stub → UI stub). Does not invent contract fields.
5. Wire all four into `make check` + CI
6. Update `_invariants.md` the same day

Until R1 is on `main`, no split lanes start.

### R2 — Extract tests (mechanical)

One commit per file. Move `#[cfg(test)]` bodies; keep the same test
names and assertions.

Priority: `auth.rs`, `socketio.rs`, `resources/folders.rs`,
`transport.rs`, `resources/chats.rs`, `completions.rs`, `mock.rs`,
`realtime.rs`, `resources/models.rs`, `ffi/session.rs`,
`ffi/realtime.rs`, `dokk-local/src/git.rs`.

### R3 — Split Rust production modules

Public API preserved via re-exports. Suggested homes (from the analysis):

- `auth/` — types, pkce, endpoints, refresh, loopback
- `socketio/` — payloads, token_store, sequence, decode, native, client
- `transport/` — types, trait, encoding, http, path
- `resources/folders/`, `resources/chats/` — types, client
- `completions/` — types, sse_parser, stream
- `client.rs` extracted from `lib.rs`
- `mock/` — routing, guard, transport
- `realtime/` — envelope, events, trait
- `ffi/session/`, `ffi/realtime/`
- `dokk-local` `git/` — types, browser, internal

Do not split R6 stub files. Do not split `chats.rs` DAG module unless
it still exceeds the cap after tests move (`chats.rs` is 477 total).

### R4 — Atomic SwiftUI

Refactor-only moves:

1. Extract `ChatBubbleMolecule` and `ChatComposerMolecule` (duplicated
   today)
2. Split `ChatListView.swift` into one type per file
3. Move `ControllerStreamSource` to `Bridge/`
4. Introduce `Shared/UI/{Atoms,Molecules,Organisms}`
5. Thin `ChatStreamModel` / `ChatListModel` toward the 300-line cap
6. Leave dual-stack routing and dead `.failed` UI unchanged

`DokkChat` / `DokkMessage` in views are UniFFI product records (P2),
not `dokk-owui` wire types. Do not invent a second record layer in
Phase R.

### R5 — Close

- `docs/architecture.md`: layers, seams, module map, dependency rules,
  UI taxonomy
- Tighten file-length baseline
- All gates green
- Handoff for the owned-server phase

## Swarm / lane map

Reuse `scripts/gate.sh`, `scripts/wave-journal.py`, and the
wave-runner pattern (implement → gates → verify → review). Phase R
lanes are `refactor/<slug>`, not `feat/<domain>`.

| Lane | Owner agent | Branch | Touches frozen? |
|---|---|---|---|
| R1 gates | integrator | `refactor/phase-r-gates` | yes — user OK first |
| auth split | `rust-core` | `refactor/owui-auth-split` | `lib.rs` via integrator |
| socketio split | `rust-core` | `refactor/owui-socketio-split` | `lib.rs` via integrator |
| transport+mock | `rust-core` | `refactor/owui-transport-split` | `lib.rs` via integrator |
| resources | `rust-core` | `refactor/owui-resource-split` | `resources/mod.rs` via integrator |
| completions+realtime+client | `rust-core` | `refactor/owui-client-split` | `lib.rs` via integrator |
| FFI session+realtime | `rust-core` | `refactor/core-ffi-split` | `ffi/mod.rs` via integrator |
| local git | `mac-tools` | `refactor/local-git-split` | `dokk-local` `lib.rs` via integrator |
| atomic UI | `swift-apple` | `refactor/apple-atomic-ui` | `Package.swift` only if target paths change |
| review | `reviewer` | — | read-only |

`allow` lists for frozen-file checks must name every **new** path a
lane creates.

## Definition of done

- R1 gates on `main` and in CI
- No production Rust module over its grandfathered baseline; new files
  under cap
- Swift UI files: one public component; views ≤200 or grandfathered
  and scheduled
- `make check` green; `swift test` green; WASM check green
- `docs/architecture.md` written
- No behavior diff in CLI/app flows beyond file layout
- Handoff note for Step 3 (owned server)

## Approvals still required

1. Merge of this docs branch to `main`
2. Frozen-file batch for R1
3. Each later frozen `mod.rs`/`lib.rs` wiring commit
