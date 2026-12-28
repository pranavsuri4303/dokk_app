# Dokk architecture

Status: live reference as of 2026-12-25. Phase R (2026-12-24) split
monoliths along existing seams and made layer direction checkable.
Binding history: `docs/plans/phase-r-architecture.md`. Current product:

| Surface | State |
|---|---|
| `dokk-server` | axum + sqlx + pgvector. Auth, chats, completions, realtime, files, knowledge, prompts, tools, users. Email/password for the web SPA; PKCE remains the native-client session path. |
| `web` | SvelteKit. Zinc is the default dark theme. Gallery is `/gallery`. Search is compact by default (`variant="plain"`); `variant="float"` floats the label. |
| Apple | SwiftUI atoms + DEBUG gallery. Mac snapshots are a local gate. Apple tests are local-only (`swift build` + `swift test`); macOS/Swift CI jobs are removed (TD-11). |
| Design | `design/tokens.json` → `DokkTheme.swift` + `tokens.css`. Themes: graphite, zinc, slate, ember, tide. |

Do not treat the Phase R non-goals below as the current product. Those lines
record what that refactor refused to change. The owned server, migrations,
and web app landed after it.

The owned server (`dokk-server`, full-stack scope) imports `dokk-domain` for
wire/DAG types — see [Owned server](#owned-server-dokk-server) below and the port
roadmap `docs/plans/server-port.md`.

## Crate graph

Direction is hard-checked (`check-module-deps.py`, no baseline):

```
dokk-cli    → dokk-owui        (CLI is not UniFFI; depends on owui directly)
dokk-core   → dokk-owui        (UniFFI boundary)
apple       → dokk-core        (Swift imports flat UniFFI records only, P2)
dokk-owui   → dokk-domain      (S1: pure domain types; re-exports preserve API)
dokk-server → dokk-domain      (owned server imports domain types, never the client)
dokk-domain                    (isolated pure leaf: chat DAG, events, error)
dokk-local                     (isolated Mac leaf: gix, PTY, Ollama)
```

- `dokk-domain` imports no sibling crate; WASM-clean (tokio sync-only).
- `dokk-owui` imports only `dokk-domain` (S1 extraction, 2026-12-24).
- `dokk-cli` never imports `dokk-core`/`uniffi`/`dokk-local`.
- `dokk-core` never imports `dokk-cli`/`dokk-local`.
- `dokk-local` imports no sibling crate.
- Swift product code never names an owui wire type (P2). `DokkChat` /
  `DokkMessage` are flat FFI records, not wire types.

## Owned server (dokk-server)

Single crate, layered like `dokk-owui`: application depends on store **ports**;
infrastructure implements them (Postgres adapters + in-memory mocks). Handlers are
testable without a network via `tower::ServiceExt::oneshot` against `build_router`
with mock stores. `app.rs`/`main.rs`/`config.rs`/`mod.rs` are composition-root wiring.

```mermaid
flowchart TD
  APP["app.rs · build_router + AppState (StoreSet)"]
  AUTH["auth/ · sessions · tokens · passwords · keys · middleware"]
  DOM["&lt;domain&gt;/ · routes + types<br/>chats · completions · models · realtime · …"]
  STORE["store/ · async port traits + records"]
  INFRA["infra/ · Pg adapters (sqlx) + mock stores"]
  DB[("Postgres + pgvector")]
  APP --> AUTH
  APP --> DOM
  AUTH --> STORE
  DOM --> STORE
  STORE --> INFRA
  INFRA --> DB
```

Each domain owns disjoint files (`src/<domain>/`, `src/store/<domain>.rs`,
`src/infra/<domain>_{pg,mocks}.rs`) so lanes swarm without conflicts; the integrator
batches router mounts and `mod.rs` declarations. Port roadmap + waves:
`docs/plans/server-port.md`.

PKCE native-client login (contract rule 2 — `sk-` keys are REST-only, realtime needs
session tokens). `authorize` sets `user_id` + `digest(code)`; `exchange` consumes the
code single-use:

```mermaid
sequenceDiagram
  participant C as Native client (CLI/app)
  participant S as dokk-server
  participant B as Browser (signed in)
  C->>S: POST sessions/requests {challenge, redirect_uri, state}
  S-->>C: {session_id}
  C->>B: open /auth/sessions/{id}
  B->>S: POST authorize (approve, session cookie)
  S->>S: set user_id + digest(code)
  S-->>B: 302 → redirect_uri?code&state
  B-->>C: loopback callback {code, state}
  C->>S: POST exchange {session_id, code, verifier, redirect_uri}
  S->>S: consume code (single-use) + verify challenge
  S-->>C: {access JWT (15 min), refresh JWT (90 d)}
  C->>S: POST refresh → rotated tokens (replay rejected)
```

## Module layers inside dokk-owui

Inner layers never import concrete outer layers. The checker
(`check-module-deps.py`) strips comments, string literals, and inline
`#[cfg(test)]` blocks, then scans `use`/path references. `lib.rs`,
`mod.rs`, `main.rs`, and `bin/` are composition-root wiring (exempt).
Unmapped files are permissive until the integrator maps them.

| Layer | Modules | Forbidden imports |
|---|---|---|
| Domain | `chats` (DAG flatten), `error`, `realtime` + `realtime/{envelope,events,rt_trait}` | reqwest, `HttpTransport`, socketio engine, native net, `crate::auth`, `crate::mock` |
| Application | `client` + `client/accessors` (`OwuiClient` use-cases), `completions` + children, `resources/*` impl | reqwest, `HttpTransport`, socketio engine, native net, `crate::mock` |
| Infrastructure | `transport`, `auth`, `socketio`, `mock` + their children; all `tests` modules | (none) |

Notes on the implemented map (authoritative: the `LAYERS` dict in
`check-module-deps.py`):

- **`completions` is application, not domain.** Its types carry
  `AuthSource` (`completions/{types,stream}.rs` import `crate::auth`), so a
  pure-domain mapping would fail. Application permits `crate::auth`.
- **Test modules map to infrastructure** regardless of parent layer: they
  use `MockTransport` (`crate::mock`), which domain/application forbid. The
  checker strips inline `#[cfg(test)]` but not separate test files, so the
  test files are mapped explicitly (auth/socketio/transport/mock/completions/
  realtime/resources tests).
- **One baselined edge:** `realtime/rt_trait.rs → crate::auth`. The
  `RealtimeTransport` trait accepts `SessionTokens` at the type level
  (contract rule 2 — an API key must never reach realtime). This is a
  deliberate domain→auth constraint, baselined in
  `module-deps-baseline.json`, not a violation to chase. It moved from
  `realtime.rs` to `rt_trait.rs` when realtime split.

## Seams — extend, never replace

These are load-bearing (analysis "what is already good"). New capability
is additive behind them (P3):

| Seam | Location | Role |
|---|---|---|
| `Transport` trait | `transport/trait_mod.rs` | async, object-safe, WASM-ready HTTP port |
| `RealtimeTransport` | `realtime/rt_trait.rs` | socket.io behind a trait; `UnimplementedRealtime` stub |
| `DokkSessionStore` | `dokk-core/src/ffi/session.rs` | foreign trait; Keychain + DEBUG-sim `FileSessionStore` |
| `MockTransport` | `mock.rs` + `mock/` | wire-shape tests without the network |
| `DokkController::dispatch` | `dokk-core/src/ffi/controller.rs` | FFI async seam |
| Flat UniFFI records | `dokk-core` root re-exports only `ffi` types | P2 at the Swift boundary |
| Design tokens | `design/tokens.json` → `DokkTheme.swift` / `tokens.css` | single source |
| `StreamSource` protocol | `apple/Shared/Features/Chat/ChatStreamModel.swift` | scriptable stream seam; tests use `ScriptedStreamSource` |

Process-wide singletons (A10) moved as-is, not replaced with a DI
framework: the `OnceLock` refresh gate (`auth/refresh.rs`), the runtime
`OnceLock` (`ffi/controller.rs`), the session side table (`ffi/session/`).

## Module map (post-split)

Split pattern: the parent file stays the module root (`mod` + `pub use`);
children live in the parent-named directory (Rust 2018 resolves children
of a non-`mod.rs` parent). Public API preserved — every previously
reachable pub item stays reachable at the same path. Zero frozen-file
edits except the `client.rs` extraction (integrator wired `lib.rs`).

### dokk-domain (`crates/dokk-domain/src/`) — S1, 2026-12-24

Pure domain extracted from dokk-owui (A3, owned-server plan S1); the server
imports this crate, never the client. `chats.rs` (DAG types + flattener,
docs trimmed to the new-file density cap; inline tests extracted to
`chats/tests.rs`, names/assertions intact), `error.rs` (`OwuiError` +
scrub helpers, verbatim), `realtime/{envelope,events}.rs` (wire shapes;
`rt_trait` stays client-side). dokk-owui keeps re-export stubs at the old
paths — public API unchanged, `lib.rs`/`mod.rs` untouched.

### dokk-owui (`crates/dokk-owui/src/`)

- `auth.rs` → `auth/{types,pkce,endpoints,refresh,loopback}.rs` + `auth/tests/{endpoints,loopback,misc,pkce,refresh,tokens}.rs`. PKCE math, session REST, refresh gate, loopback server separated.
- `socketio.rs` → `socketio/{payloads,token_store,sequence,decode,native,client}.rs` + `socketio/tests/*`. Native engine keeps `#[cfg(not(target_arch = "wasm32"))]` (R7).
- `transport.rs` → `transport/{types,trait_mod,encoding,http,path}.rs` + tests. `validate_uuid` lives in `transport/path.rs` (cross-domain move to chats is later). `mock.rs` → `mock/{routing,guard,transport}.rs` + tests.
- `completions.rs` → `completions/{types,sse_parser,stream}.rs` + tests.
- `realtime.rs` → `realtime/{envelope,events,rt_trait}.rs` + tests.
- `client.rs` + `client/accessors.rs` — `OwuiClient` extracted from `lib.rs` (integrator wiring: `pub mod client; pub use client::OwuiClient;`). `lib.rs` unit tests → `tests/client_wire.rs` (integration, public API only).
- `resources/{chats,folders,models}.rs` → `{chats,folders,models}/{types,client|core+extra}.rs` + `tests/{part1,part2}.rs`. `resources/mod.rs` untouched. ~43 R6 resource stubs unchanged (A11).
- `chats.rs` — re-export stub; DAG types + flattener live in `dokk-domain` (S1).

### dokk-core (`crates/dokk-core/src/ffi/`)

- `session.rs` → `session/{inner,store,fixtures,state}.rs` + tests. `DokkSessionStore` seam extended, side tables moved as-is.
- `realtime.rs` → `realtime/{events,subscription,controller_ext,mapping}.rs` + tests.
- `ffi/mod.rs` untouched. ~43 R6 FFI stubs unchanged. `ffi/auths.rs` (409) grandfathered.

### dokk-local (`crates/dokk-local/src/`)

- `git.rs` → `git/{types,browser,internal}.rs` + tests. `lib.rs` untouched.

### dokk-cli

- Not split (under cap except `cmd/verify.rs` 410, `config.rs` 405 — grandfathered, scheduled later). CLI builds `CompletionRequest`/`SessionTokens` directly (A12, its application layer today).

## Swift UI taxonomy

One public `View`/`@Observable` component per file (`check-ui-atomicity.py`,
baseline now empty). Generated code (`DokkTheme`, `Bindings/`) excluded.

- `apple/Shared/UI/Molecules/` — `ChatBubbleMolecule`, `ChatComposerMolecule` (shared across both chat stacks; appearance preserved). `Atoms/` and `Organisms/` are reserved for future lanes.
- `apple/Shared/Features/Chat/` — `ChatStreamModel` (thin, ≤300) + `ChatStreamModel+StreamEngine`, `ChatStreamView`, `StreamItemTypes`.
- `apple/Shared/Views/` — `ChatListView`, `MessageListView`, `MessageBubbleView` (one type per file).
- `apple/Bridge/` — `ChatStreamModelBridge` (`ControllerStreamSource` + `InternalStreamListener`, the infrastructure adapter), `StreamingChatView`.

**DIP fix (A5, root cause):** `ChatStreamModel` (Shared) no longer
constructs its own adapter. It keeps `init(streamSource:)` (tests) and
`init(controller:streamSource:)` (both injected). The Bridge-side
`convenience init(controller:)` constructs `ControllerStreamSource` and
delegates. `ChatListView.streamingDestination` is injected from the app
composition roots (`DokkMacView`/`DokkiOSView`); controller present →
stream stack, absent → legacy `MessageListView`. Routing behavior
identical. No DI framework — constructor/closure injection only.
`Package.swift` untouched.

The two chat stacks remain separate (A4 — merging is a behavior change,
waits). Dead `.failed` UI unchanged (A9 — `ChatListModel.load()` still
swallows errors; wiring failure is later).

## Deterministic gates (P7)

`make check` runs the local Mac gate: fmt-check, lint, test,
tokens-check, icons-check, contract-check, secret-check, citations-check,
migration-safety-check, wire-coverage-check, comment-check, realtime-check,
file-length-check, module-deps-check, ui-atomicity-check, scaffold-check,
contrast-check, ui-tokens-check, shell-check, agents-check, swift-lint.
Linux CI runs `make check-linux` (the same list without swift-lint).
UI/FFI lanes additionally run `make ffi` + `swift build` +
`swift test`; owui lanes run the WASM check
(`cargo check -p dokk-owui --target wasm32-unknown-unknown`).

Architecture gates added in R1:

- **file-length ratchet** (`check-file-length.py`): Rust prod 400 / tests
  500; Swift views 200 / other 300. Over-cap files grandfathered at
  `wc -l` until a split lowers them; `--update-baseline` after each split.
  Baseline now 6 files (S1 lowered `chats.rs` out of grandfathering).
- **module-deps** (`check-module-deps.py`): crate direction (hard) +
  layer direction (baselined mixed edges). 1 baselined edge.
- **ui-atomicity** (`check-ui-atomicity.py`): one public component per
  Swift UI file. Baseline empty.
- **comment-density** (`check-comment-density.py`): new files ≤0.30;
  existing hold baseline +0.02. TD-1 lowers baselines.
- **wire-coverage** (`check-wire-coverage.py`): every implemented endpoint
  has a wire test (R4); contract slices report pending/gap.
- **realtime** (`check-realtime.py`): contract rules 2/3 greps (no API key
  on socket.io, CONNECT/rotation/events:chat shapes, sequence resync,
  redacted Debug, `session_id` never fabricated).
- **scaffolder** (`scaffold-domain.py`): slice → owui/FFI/CLI/UI stubs;
  self-test gate. Emits the R6 stub shape, invents no contract fields.

`scripts/gate.sh` serializes builds machine-wide (one lock, shared
`CARGO_TARGET_DIR`), aborts <2 GiB disk, warns <5 GiB.
`scripts/wave-journal.py` records durable per-lane verdicts in the git
common dir (survives session restarts).

## Known checker approximations

Documented, not chased (refactor-only; fixing these is later work):

1. **`realtime/rt_trait.rs → crate::auth` baselined edge.** Deliberate
   rule-2 type-level constraint (see layers above).
2. **`check-wire-coverage.py` `domain_of()` keys on file stem.** Split
   children misattribute to phantom domains (`auth/endpoints.rs` →
   "endpoints", `resources/folders/core.rs` → "core", etc.) while the
   parent contract domain shows `impl=0`. The R4 hard check is global and
   correct; only the per-domain report and contract-gap detection degrade.
   Fix: attribute child files to the parent module domain (with the
   `resources/<name>` special case) before trusting `docs/coverage.md`.
3. **`check-realtime.py` evidence strings hardcode `socketio.rs:LINE`**
   even when the matching line lives in a child module. Cosmetic.
4. **R1 reviewer observations (zero hits in today's tree):** nested block
   comments not handled by the file-length/atomicity comment strippers
   (module-deps handles them); `#[cfg(test)]` on struct fields / match arms
   not fully stripped; scaffolder keyword list omits some Rust 2024
   reserved words.

## Grandfathered / scheduled later

Not split in Phase R (under cap or scheduled):
`cmd/verify.rs` 410, `config.rs` 405, `ffi/auths.rs` 409,
`ChatStreamView.swift` 273, `ChatListModelTests.swift` 380,
`ChatStreamModelTests.swift` 575, R6 stub files, `ChatListModel.swift`
(already under cap).

## What Phase R did NOT do (preserved non-goals)

No owned-server crate, no DB migration, no web app, no contract/wire-shape
changes, no P4 bugfixes (A9), no FFI catch-up for folders/pins/knowledge
(A8), no chat-stack merge (A4), no new DI container, no new crates, no
vendor edits. Findings A8/A9 are recorded for later phases, not fixed.
