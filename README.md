# Dokk

Native macOS + iOS AI workspace. A shared Rust core (UniFFI → XCFramework) behind
SwiftUI apps, operating as a thin client to a self-hosted Open WebUI v0.14.3 server
("rocket-server") — plus Mac-native power tools: fast git browsing, an embedded
terminal, and a local Ollama fallback.

The server owns auth, chat history and cross-device sync, RAG/Knowledge Bases, MCP
integrations, remote shell, and the agentic loop. Dokk owns the clients, the core,
the design system, and the CLI. Full details: `CLAUDE.md` (engineering playbook) and
`SPEC.md` (product spec).

## Prerequisites

- Xcode 26+ (macOS and iOS SDKs, `xcrun`, `swift`)
- Rust via rustup (stable; `rust-toolchain.toml` pins the toolchain, rustfmt, clippy)
- `python3` (stdlib only — runs `scripts/gen-tokens.py`)
- Tailscale, logged into the `falcon-lydian` tailnet
- Account on rocket-server: `https://rocket-server.falcon-lydian.ts.net:8443/`
- Optional (local fallback): Ollama at `http://localhost:11434`

## Quickstart

```sh
git clone git@github.com:pranavsuri4303/dokk.git
cd dokk_app

source "$HOME/.cargo/env"   # if cargo is not on PATH

make check                              # fmt-check + lint + test + tokens-check
cargo run -p dokk-cli -- --help         # the `dokk` CLI (login/status/models/chats/ask/repo-context)
make tokens                             # regenerate DokkTheme.swift + tokens.css
make ffi                                # build the Swift XCFramework (scripts/build-xcframework.sh)
```

Open `apple/Package.swift` in Xcode (or build via `xcodebuild`) for the macOS/iOS apps.

## Architecture map

```
SwiftUI (apple/macOS, apple/iOS, apple/Shared)
  └─ Dokk XCFramework (UniFFI-generated Swift bindings, apple/Shared/Bindings)
      └─ dokk-core      flat types: DokkChat · DokkMessage · DokkModel · DokkController
          └─ dokk-owui  pure-Rust OWUI client: PKCE auth, DAG flattener, completions,
                        socket.io realtime, async transport (WASM-ready)
              └─ rocket-server Open WebUI v0.14.3 (REST + /ws/socket.io)

macOS only: dokk-local (gix · portable-pty · Ollama localhost:11434), cfg-gated
CLI:        dokk-cli → dokk-owui directly (no FFI)
Design:     design/tokens.json → scripts/gen-tokens.py → DokkTheme.swift + tokens.css
```

Hard rules for contributors live in `CLAUDE.md`, including the five mandatory
Open WebUI API contract rules. The versioned API contract is
`docs/api/openapi-subset.json` (the server's `/openapi.json` is disabled in prod).

## Repo layout

```
dokk/
├── Cargo.toml                  # workspace; shared deps; lints (pedantic, unsafe_code=deny)
├── Makefile                    # fmt, lint, test, tokens, check, cli, ffi
├── rust-toolchain.toml         # stable + rustfmt + clippy
├── CLAUDE.md                   # engineering playbook (contract rules, git policy)
├── SPEC.md                     # v1 product spec
├── crates/
│   ├── dokk-owui/              # OWUI client: auth.rs, chats.rs (DAG), completions.rs,
│   │                           # realtime.rs, resources.rs, transport.rs
│   ├── dokk-core/              # UniFFI boundary (staticlib/cdylib)
│   ├── dokk-local/             # macOS-only: git.rs, pty.rs, ollama.rs
│   └── dokk-cli/               # binary `dokk` (clap)
├── apple/
│   ├── Package.swift           # Swift package for shared + app targets
│   ├── Shared/                 # Theme/DokkTheme.swift, Bindings/, shared app code
│   ├── macOS/                  # macOS app target
│   └── iOS/                    # iOS app target
├── design/
│   ├── tokens.json             # single source of truth for the design system
│   └── generated/tokens.css    # generated (do not edit)
├── scripts/
│   ├── gen-tokens.py           # deterministic token generator (--check supported)
│   └── build-xcframework.sh    # aarch64-apple-darwin + ios + ios-sim → XCFramework
├── docs/
│   └── api/openapi-subset.json # hand-curated OWUI v0.14.3 contract
└── .github/workflows/ci.yml    # make-check equivalent on macos-14
```

## Milestones

| Milestone | Delivers |
|---|---|
| M1 OWUI client core | `dokk` CLI completes PKCE login, lists models/chats, flattens real DAGs, streams a completion; tests + `make check` green |
| M2 FFI + app skeleton | XCFramework consumed by both apps; macOS chat list + live streaming; iOS builds for simulator |
| M3 Mac local tools | gix repo browser, embedded PTY, Ollama fallback — all macOS-only |
| M4 Polish + CLI parity + CI | tokens drive 100% of UI, `repo-context` command, full CI and docs |
