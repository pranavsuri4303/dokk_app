# SPEC.md — Dokk v1 product specification

## Product statement

Dokk is a native macOS + iOS AI workspace that turns a self-hosted Open WebUI v0.14.3
server into a first-class desktop and mobile experience: fast, offline-capable local
tools; a shared Rust core behind UniFFI; and a design system with a single source of
truth. Dokk is a thin client for everything the server owns (auth, history, RAG, MCP,
agentic loops) and a power tool for everything the server cannot do (native git
browsing, embedded terminal, local model fallback).

> **Scope note (2026-12-23):** v1 expanded to native-everywhere (macOS,
> Windows, Linux, iOS, Android) over the shared Rust core — see "Non-goals
> and scope" below and `docs/plans/scope-2026-12-23-native-everywhere.md`.
> The full product-statement restructure follows the core seams.

**Target users:** developers and power users running private AI infrastructure who
want their chat history, knowledge bases, and agent tools to follow them across
devices via their own server, while keeping native speed, keyboard-driven workflows,
and Mac-local capabilities on the desktop.

## Feature ownership

| Owned by Open WebUI (never rebuild) | Owned by Dokk |
|---|---|
| Auth and user management; PKCE session issuance and refresh | PKCE client flow: session request, loopback `127.0.0.1` callback, token store, 15-minute refresh, validity probe |
| Chat persistence and cross-device sync (UUID-keyed DAG history) | DAG flattening (`currentId → root`) in `dokk-client` with exhaustive tests; branch-aware linear rendering |
| RAG and Knowledge Bases (open-webui / oikb) | KB browsing and citation rendering in native UI; no client-side retrieval |
| MCP integrations via mcpo (GitHub, Slack) | Native rendering of tool-call / tool-result events in the conversation view |
| Remote Mac shell and files via open-webui / open-terminal | Rendering of terminal/file events; plus `dokk-local` native terminal and file tools independent of the server |
| Server-side agentic loop (driven by `chat_id`, `id`, `session_id`, `stream` in the completion request) | Streaming client over socket.io on a PKCE session; cancel/retry UX; SSE fallback handling |
| Subagents as Workspace Models (selected by model id) | Model picker, subagent invocation by id, native rendering of subagent tool/citation events |
| Model catalog and metadata | **Patch-along diff review UX:** when a subagent or open-terminal run proposes file edits, Dokk renders the proposed hunks inline in the conversation as a reviewable, scrollable diff (per-hunk accept/reject, context from the local repo via `gix`); the edit itself is executed server-side, Dokk only reviews and displays |

## Crate responsibilities

| Crate | Purpose | Dependencies allowed | Dependencies banned |
|---|---|---|---|
| `crates/dokk-client` | Pure-Rust Dokk client SDK over the Open WebUI v0.14.3 wire contract: `auth.rs` (PKCE sessions), `chats.rs` (DAG flattener), `completions.rs`, `realtime.rs` (socket.io), `resources.rs` (models/KB), `transport.rs` (async trait) | serde, serde_json, thiserror, async-trait, WASM-safe HTTP/WS impls | Any macOS-only crate (`gix`, `portable-pty`, `security-framework`); `uniffi`; `unsafe` (`#![forbid(unsafe_code)]`) |
| `crates/dokk-core` | UniFFI boundary: flat, Swift-friendly records `DokkChat`, `DokkMessage`, `DokkModel` and the `DokkController` service | `dokk-client`, `uniffi`, `dokk-local` only behind `#[cfg(target_os = "macos")]` with flat types | Async or generic types crossing the FFI; macOS-only types leaking into non-mac paths |
| `crates/dokk-local` | macOS-only local tools: `git.rs` (gix status/diff), `pty.rs` (portable-pty embedded terminal), `ollama.rs` (local fallback at `http://localhost:11434`); every module `#[cfg(target_os = "macos")]` | gix, portable-pty, reqwest (rustls-tls only), tokio | `uniffi` — this crate must never push mac-only types across the FFI boundary |
| `crates/dokk-cli` | Binary `dokk` (clap): `login`, `status`, `models`, `chats`, `ask`, `repo-context` | `dokk-client` (directly, no FFI), clap, tokio | `dokk-core`/`uniffi` (CLI consumes the pure core, not the FFI); `unsafe` (`#![forbid(unsafe_code)]`) |

## Data flow

```mermaid
flowchart LR
  subgraph mac["macOS app"]
    UI1[SwiftUI views]
    LOC[dokk-local\n gix · portable-pty · Ollama]
  end
  subgraph ios["iOS app"]
    UI2[SwiftUI views]
  end
  CLI[dokk CLI\n (clap)]

  UI1 --> XCF[Dokk XCFramework\n UniFFI Swift bindings]
  UI2 --> XCF
  XCF --> CORE[dokk-core\n DokkChat · DokkMessage · DokkModel · DokkController]
  CORE --> CLIENT[dokk-client\n DAG flattener · PKCE auth · REST + socket.io]
  CLI --> CLIENT
  CLIENT -->|REST /api/v1/*| SRV[rocket-server\n Open WebUI v0.14.3]
  CLIENT -->|/ws/socket.io on PKCE session| SRV
  LOC -->|http://localhost:11434| OLL[(Ollama)]
  UI1 --> LOC
```

The CLI bypasses UniFFI and talks to `dokk-client` directly over the same async
transport. `dokk-local` is wired into the macOS app (and, cfg-gated, into
`dokk-core`); it never appears in the iOS or WASM build graph.

## Execution — full-client port plan

The milestones below are executed through `docs/plans/full-client-port.md` (v2):
Phase 0 sequential scaffold/fix PRs → Phase 1 chat-first wedge (M1+M2) → Phase 2
swarm sub-waves covering all remaining wire-compat domains → Phase 3 macOS-native tools
(M3) and polish/CLI parity (M4). Binding additions:

- **Product principles P1–P7** (plan §0): Dokk extends Open WebUI — parity is the
  floor, not the ceiling. Dokk-native features (plan §5.4: DAG branch navigation,
  command palette, offline cache/outbox, local search, notifications) are
  first-class. Wire types never reach SwiftUI; the FFI record surface is the
  product API; every UI lane meets the P4 UX quality bar. Problems are fixed at
  the root, and nonsensical OWUI behavior — even a shipped feature — is
  addressed, never silently copied (P6). Deterministic gates (lint/tests/CI/
  scripts) run before LLM review; architecture and process machinery stay
  minimal (P7).
- **Ground truth:** contract fields are evidenced from the SHA-pinned
  `vendor/open-webui` submodule (v0.14.3) or recorded live observations — never
  from assumption. The 2026-12-23 audits (`docs/plans/audit-2026-12-23.md`)
  supersede earlier hand-written contract claims where they conflict.
- **Coverage tracking:** `docs/coverage.md` matrix (domains × contract/client/ffi/
  cli/ui), initialized in Phase 0.7 and updated by the merge train.

## Milestones

### M1 — Dokk client SDK core
Exit criteria:
- `dokk login` completes a PKCE session against rocket-server (loopback callback,
  token refresh verified across a 15-minute window).
- `dokk models` lists server models.
- `dokk chats` lists real chats and flattens real DAGs.
- `dokk ask` completes a full streaming round-trip (server-side agentic loop,
  deltas over socket.io with the `chat_id`/`id`/`stream` body plus `session_id` =
  the socket.io sid whenever a realtime connection exists — audit §2.1).
- Unit tests cover DAG edge cases: branching, mid-branch `currentId`, orphans,
  and both timestamp units.
- `make check` green.

### M2 — FFI + app skeleton
Exit criteria:
- `scripts/build-xcframework.sh` produces a Swift XCFramework (macOS + iOS +
  iOS-sim staticlibs + UniFFI bindings) consumed by both apps via `apple/Package.swift`.
- macOS app shows the real chat list and a conversation view with live streaming from
  rocket-server.
- iOS app compiles and runs in the simulator against the same core.

### M3 — Mac local tools
Exit criteria:
- `dokk-local` repo browser shows git status/diff via `gix` in the macOS UI.
- Embedded PTY terminal (portable-pty) usable from the app.
- Ollama fallback surfaces in the model list and answers a prompt when the server is
  unreachable.
- All of it `#[cfg(target_os = "macos")]`-enforced; iOS build unaffected.

### M4 — Polish + CLI parity + CI maturity
Exit criteria:
- Design tokens drive 100% of UI color/spacing (zero hardcoded values in
  `apple/**`; `make tokens-check` in CI guarantees drift-free).
- `dokk repo-context` ships (compact repo summary for prompt injection, gix-backed).
- Full CI: workspace job green on every PR to main; branch policy enforced.
- Documentation complete: docs/agents/_playbook.md, SPEC.md, README.md, API contract current.

## Non-goals and scope (v1)

- No authentication implementation — Open WebUI owns auth end to end.
- No client-side RAG pipeline, embeddings, or retrieval — the server owns it.
- No client-side agent/MCP orchestration — the agentic loop stays server-side.
- **Platform scope (amended 2026-12-23):** v1 ships native macOS, Windows,
  Linux, iOS, and Android apps over the shared Rust core. Web via the
  WASM-ready core remains a target; v1 inclusion is unconfirmed (open
  question in the scope record). See
  `docs/plans/scope-2026-12-23-native-everywhere.md`.
- **Multi-user (amended 2026-12-23):** per-user spaces on the server are in
  scope; backend (OWUI on the Linux server vs Supabase) decided at the
  post-core restructure. Server-mediated GitHub repo→project→KB/memory
  ingestion and remote prompting are in scope (server-side, not client loops).
