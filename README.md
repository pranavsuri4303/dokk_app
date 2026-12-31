# Dokk

[![CI](https://github.com/pranavsuri4303/dokk_app/actions/workflows/ci.yml/badge.svg)](https://github.com/pranavsuri4303/dokk_app/actions/workflows/ci.yml)
[![Release](https://github.com/pranavsuri4303/dokk_app/actions/workflows/release.yml/badge.svg)](https://github.com/pranavsuri4303/dokk_app/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

An open-source (MIT) AI workspace you own end to end: an owned Rust server over your
own Postgres, with native macOS/iOS apps, a first-class CLI, and a web app on a shared
Rust core. Open WebUI v0.14.3 is the behavioral reference (the API contract floor), not
a runtime dependency — Dokk owns the whole stack and improves on it.

```mermaid
flowchart TD
  subgraph clients["Clients"]
    MAC["macOS app (SwiftUI)"]
    IOS["iOS app (SwiftUI)"]
    CLI["dokk CLI"]
    WEB["web app (Svelte)"]
  end
  subgraph core["Shared Rust core"]
    CORE["dokk-core · UniFFI → XCFramework"]
    CLIENT["dokk-client · client SDK (WASM-ready)"]
    DOM["dokk-domain · wire + DAG types"]
  end
  SRV["dokk-server · axum + sqlx<br/>auth · chats · completions · realtime · RAG"]
  PG[("Postgres + pgvector")]
  LLM["LLM providers<br/>OpenAI-compatible · Ollama"]
  MAC --> CORE
  IOS --> CORE
  CORE --> CLIENT
  CLI --> CLIENT
  CLIENT --> DOM
  CLIENT -->|"REST + /ws/socket.io"| SRV
  WEB -->|REST| SRV
  SRV --> PG
  SRV --> LLM
```

`dokk-local` adds macOS-only power tools (gix git browsing, an embedded PTY, a local
Ollama fallback). The agentic loop, RAG, MCP, and subagents run **server-side**; clients
never orchestrate them. Architecture detail: [`docs/architecture.md`](docs/architecture.md).
Agent entry: [`AGENTS.md`](AGENTS.md). Engineering playbook + the five API contract rules: [`docs/agents/_playbook.md`](docs/agents/_playbook.md).

## Live server

The running instance is tailnet-only right now. Join the `falcon-lydian` tailnet, then use:

| Surface | URL |
|---|---|
| API / health | [`https://rocket-server.falcon-lydian.ts.net:8443/health`](https://rocket-server.falcon-lydian.ts.net:8443/health) |
| API base (Apple, CLI, clients) | [`https://rocket-server.falcon-lydian.ts.net:8443`](https://rocket-server.falcon-lydian.ts.net:8443) |
| Public hostname (deferred) | [`https://dokk.pranav-suri.com`](https://dokk.pranav-suri.com) |

`GET /` on `:8443` stays API-only until an approved stable tag deploys the web bundle and the host points that port at Caddy.
Ops detail: [`docs/ops-runbook.md`](docs/ops-runbook.md). CI/CD runners and caches: [`docs/ci.md`](docs/ci.md).

## Quickstart — run the server locally

Requires Docker (Colima on macOS: `colima start`), Rust via rustup, and `python3`.

```sh
source "$HOME/.cargo/env"   # if cargo is not on PATH
make db-up                  # pgvector:16 container on localhost:5433 (disposable)
make server                 # runs dokk-server on 127.0.0.1:18080, auto-migrates,
                            # generates a dev JWT secret into .env (0600) once
```

The first signup becomes admin. Later signups stay open (default role `user`) until an admin turns signup off. Point any client at it:

```sh
cargo run -p dokk-cli -- --server http://localhost:18080 login
make server-smoke           # boots the binary + runs the end-to-end auth/PKCE flow
```

## Quickstart — clients against an existing server

```sh
make check                  # the full deterministic gate bundle (Mac; Linux CI uses make check-linux)
cargo run -p dokk-cli -- --help
make tokens                 # regenerate DokkTheme.swift + tokens.css
make ffi                    # build the Swift XCFramework
```

Open `apple/Package.swift` in Xcode for the macOS/iOS apps; the sign-in screen accepts
any server URL. The CLI takes `--server` or `$DOKK_SERVER`.

## Repo layout

```
crates/
  dokk-domain/   wire + chat-DAG types shared by client and server
  dokk-client/   client SDK: PKCE auth, DAG flattener, completions,
                 socket.io realtime, async transport (WASM-ready)
  dokk-core/     UniFFI boundary → XCFramework (flat product types)
  dokk-server/   owned server: axum app, store ports, Postgres adapters, migrations
  dokk-local/    macOS-only: gix · portable-pty · Ollama
  dokk-cli/      binary `dokk`
apple/           SwiftUI macOS + iOS apps, Shared/ (Theme, Bindings, Features)
design/          tokens.json → generated DokkTheme.swift + tokens.css
docs/api/domains/  per-domain contract slices (vendor-cited); aggregate is generated
docs/plans/server-port.md  server port roadmap (swarm waves)
scripts/         deterministic gates + generators + dev-server.sh + server-smoke.sh
```

## How work lands

Deterministic checks are the merge bar: `make check` on the Mac (fmt, clippy, tests, icons, contract +
citation validators, migration-safety, wire-coverage, comment-density, file-length, module-deps, contrast,
token-usage, secret-scan, shellcheck, agents, swift-lint) and `make check-linux` on the
Linux runner, **plus** flow integration tests and an HTTP smoke test. No mandatory per-lane LLM review. Lanes swarm in isolated worktrees with
disjoint file ownership; the integrator ff-merges in dependency order at a wave-level
checkpoint. Server port waves: foundation → chat loop → realtime + resources → knowledge
→ ops + web ([`docs/plans/server-port.md`](docs/plans/server-port.md)).

## License

MIT — see [`LICENSE`](LICENSE) and [`docs/legal.md`](docs/legal.md) for vendor notices.
