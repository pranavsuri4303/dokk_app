# Architecture analysis — 2026-12-23

In-depth read of the current Dokk tree before Phase R. Evidence is from
source on branch `docs/fullstack-inventory-scope` plus live inventory in
`docs/infra-inventory.md`. No production or behavior changes were made.

**Verdict: yes, architecture work is required before the owned-server
rewrite.** The crate graph and the three canonical seams are sound. The
debt is inside files and in the Swift surface: god modules, tests glued
to production, mixed layers, dual chat stacks, and missing gates. Phase R
should split and gate that structure. It should not invent a new crate
mesh or “fix” behavior.

## What is already good

These are load-bearing and must be extended, not replaced:

| Seam | Location | Why it stays |
|---|---|---|
| `Transport` trait | `crates/dokk-owui/src/transport.rs:388-413` | Async, object-safe, WASM-ready HTTP port |
| `RealtimeTransport` | `crates/dokk-owui/src/realtime.rs:312-361` | Socket.io behind a trait; unimplemented stub exists |
| `DokkSessionStore` | `crates/dokk-core/src/ffi/session.rs:40-48` | Foreign trait; Keychain + DEBUG-sim file store |
| `MockTransport` | `crates/dokk-owui/src/mock.rs` | Wire-shape tests without the network |
| `DokkController::dispatch` | `crates/dokk-core/src/ffi/controller.rs:97-115` | FFI async seam |
| Flat UniFFI records | `dokk-core` root re-exports only `ffi` types | P2 holds at the Swift boundary |
| Design tokens | `design/tokens.json` → `DokkTheme` / `tokens.css` | Single source |
| Deterministic gates | `make check` (14 steps) + CI WASM/Swift | P7 already practiced |

Crate direction today:

```
dokk-cli  → dokk-owui          (intentional; CLI is not UniFFI)
dokk-core → dokk-owui
apple     → dokk-core (UniFFI)
dokk-local                     (isolated Mac leaf: gix, PTY, Ollama)
```

`dokk-cli` depending on `dokk-owui` rather than `dokk-core` is correct.
Forcing the CLI through UniFFI would be a regression.

## Measured shape

130 Rust files; 18 are ≥400 lines; 25 are ≥200. Swift production views
and models are few, but several files hold more than one component.

Largest Rust files, production vs inline tests (`#[cfg(test)]`):

| File | Total | Prod | Tests |
|---|---:|---:|---:|
| `dokk-owui/src/auth.rs` | 1961 | 1092 | 869 |
| `dokk-owui/src/socketio.rs` | 1624 | 932 | 692 |
| `dokk-owui/src/resources/folders.rs` | 1314 | 713 | 601 |
| `dokk-owui/src/transport.rs` | 1167 | 765 | 402 |
| `dokk-owui/src/resources/chats.rs` | 1140 | 504 | 636 |
| `dokk-owui/src/completions.rs` | 1047 | 559 | 488 |

Extracting tests is necessary and not sufficient: every production half
above is still over the proposed 400-line cap.

Swift:

| File | Lines | Issue |
|---|---:|---|
| `ChatStreamModel.swift` | 505 | Model + stream adapter + listener + parsers |
| `ChatStreamView.swift` | 343 | One public view, many inline molecules |
| `ChatListModel.swift` | 296 | List + auth state machine + legacy stream |
| `DokkCoreBridge.swift` | 275 | Bridge + stream listener |
| `ChatListView.swift` | 262 | Four views in one file |

## Findings

Severity: **block** = Phase R must address; **later** = real, but not
refactor-only; **keep** = do not “clean up” in Phase R.

### A1 — God files mix layers (block)

`auth.rs` holds PKCE math, session REST, a process-wide refresh gate
(`OnceLock` at `:717`), a loopback HTTP server (`:850-1091`), and 869
lines of tests. `socketio.rs` holds payload builders, token store,
sequence tracking, envelope decode, the native engine, and the
`RealtimeTransport` impl. `transport.rs` owns HTTP encoding and also
`validate_uuid`, a chats-domain rule (`:448-476`).

One file, several reasons to change. That is the SOLID failure.

### A2 — Tests inflate every large module (block)

The repo’s default is inline `#[cfg(test)]`. Only two integration test
files exist (`dokk-owui/tests/realtime_fixture.rs`,
`dokk-local/tests/pty_echo.rs`). Moving tests to sibling `*_tests.rs` or
`tests/` modules is the cheapest first split and must not change
assertions.

### A3 — Layers exist as crates, not as modules (block)

`dokk-owui` is simultaneously domain (DAG flatten, wire shapes),
application (`OwuiClient`), and infrastructure (HTTP, PKCE loopback,
socket.io). That was acceptable for a thin client. The owned server will
need the same domain types. If Phase R leaves auth/socket/HTTP mixed
with DAG and wire shapes, the server rewrite will copy the tangle.

Phase R should introduce **module layers inside existing crates**, plus
a dependency checker. New crates (`dokk-domain`, `dokk-server`) wait
until the server phase, after the module map is real.

### A4 — Dual Swift chat stacks (block, extract only)

`ChatListView.swift:86-95` picks `ChatStreamView` when a controller
exists, else legacy `MessageListView`. Composer chrome and bubble
layout are duplicated (`ChatStreamView` vs `ChatListView` /
`MessageBubbleView`). `ChatListModel` still talks to `DokkController`
for login (`ChatListModel.swift:39`) because auth is on the concrete
`DokkCoreBridge`, not `DokkBridgeProtocol`.

Phase R extracts shared atoms/molecules and splits files. Merging the
two stacks is a behavior change and waits.

### A5 — Streaming adapter lives in the view-model file (block)

`ControllerStreamSource` / `InternalStreamListener` sit in
`ChatStreamModel.swift:408-491`. Comments already say they belong in
the bridge. Move them; keep the `StreamSource` protocol on the model
so tests stay scriptable.

### A6 — No atomic UI taxonomy (block)

There is no `apple/Shared/UI/{Atoms,Molecules,Organisms}` tree.
`ChatListView.swift` defines four view types. Tokens are mostly used;
literals remain (`SignInView.swift:21` system font 48, bubble
`maxWidth: 460`).

### A7 — Missing architecture gates (block)

`make check` has no file-length ratchet, no layer/import checker, no
one-component-per-view-file check, and no domain scaffolder. Comment
density already has the `--update-baseline` pattern to copy.

### A8 — FFI lags implemented owui domains (later)

`resources/folders.rs` and `pins.rs` are implemented. `lib.rs:168-177`
still calls them R6 stubs. `ffi/folders.rs` still returns
`Unimplemented`. Wiring FFI is coverage work, not Phase R.

### A9 — Dead P4 error branches (later)

`ChatListView` renders `LoadState.failed`, but `ChatListModel.load()`
always ends `.loaded` (`ChatListModel.swift:91-92`). Wiring failure is
a behavior change. Record it; do not fix it in Phase R.

### A10 — Process-wide singletons (keep, document)

`OnceLock` runtime in `ffi/controller.rs`, session side table in
`ffi/session.rs:302-305`, refresh gates in `auth.rs:717`. These are
composition-root / single-flight mechanisms. Phase R may move them
into named modules; it must not replace them with a new DI framework.

### A11 — Stub sprawl (keep)

~43 owui resource stubs and ~43 FFI stubs are the R6 convention. Do
not delete or “simplify” them in Phase R. The scaffolder should emit
the same stub shape for new domains.

### A12 — CLI sees owui types (keep)

`dokk-cli` builds `CompletionRequest` and `SessionTokens` directly.
That is the CLI’s application layer today. A shared use-case crate can
come with the server; Phase R only splits CLI files that exceed caps
(`verify.rs` 410, `config.rs` 405).

## What Phase R must not do

- No owned-server crate, no DB migration, no web app
- No contract or wire-shape changes
- No P4 bugfixes, no FFI catch-up for folders/pins/knowledge
- No merging of the two chat stacks
- No new DI container, no crate explosion
- No silent edits to frozen files (`lib.rs`/`mod.rs`, Cargo, Makefile,
  `scripts/**`, `Package.swift`, `DokkBridge.swift`, CI)

## Target after Phase R

- Existing gates plus file-length ratchet, layer checker, UI atomicity
- God files split; tests beside production, not inside it
- Module map that a later `dokk-server` can import for domain types
- Swift: one component per file, shared composer/bubble, thin models
- `docs/architecture.md` describing layers, seams, module map, UI taxonomy
- Behavior identical: `make check` + `swift test` green before and after

The execution plan is `docs/plans/phase-r-architecture.md`.
