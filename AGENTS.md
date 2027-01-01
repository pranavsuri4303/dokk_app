# Dokk

Open-source AI workspace: owned Rust server, Postgres, web, Apple apps, CLI, shared Rust core. Open WebUI v0.14.3 is the wire-compat floor, not a runtime dependency — Dokk's own server runs the agentic loop.

This file is the single harness-agnostic instruction source. Closest nested `AGENTS.md` wins for local ownership; `docs/agents/_playbook.md` + `docs/agents/_invariants.md` + `.agents/skills/` complete it. No harness-specific files (no `CLAUDE.md`, `.claude/`, `.cursorrules`, `copilot-instructions.md`, etc.). Explicit user instructions override all.

## Read first

1. [`docs/agents/_invariants.md`](docs/agents/_invariants.md) — P1–P7, R1–R9, contract summary, git, gates
2. [`docs/agents/_playbook.md`](docs/agents/_playbook.md) — five API contract rules and operator git/checkpoint rules
3. Nearest crate/app `AGENTS.md`
4. [`docs/architecture.md`](docs/architecture.md) when the change crosses crates

Do not paste those rules into crate cards or source comments.

## Commands

```sh
source "$HOME/.cargo/env"   # if cargo is missing
make check                  # fmt, clippy, tests, contract, secrets, ratchets (includes swift-lint)
make check-linux            # same gate without swift-lint; Linux CI runs cheap gates, then the server binary, then clippy and tests
make ci-lint                # actionlint + path-classify and cargo-env self-tests
make test-db                # dokk-server PG suite; required when touching crates/dokk-server
make db-up && make server   # local owned server on :18080
make web-check              # web build + svelte-check + prettier + a11y
make ffi                    # UniFFI XCFramework
make icons                  # regenerate Lucide icon catalogs
```

`make check` skips Postgres tests. Server lanes are not green without `make test-db`.

## Nested cards

| Path | Owns |
|---|---|
| [`crates/dokk-domain/AGENTS.md`](crates/dokk-domain/AGENTS.md) | wire + DAG types |
| [`crates/dokk-client/AGENTS.md`](crates/dokk-client/AGENTS.md) | client SDK (wire-compat) |
| [`crates/dokk-core/AGENTS.md`](crates/dokk-core/AGENTS.md) | UniFFI boundary |
| [`crates/dokk-cli/AGENTS.md`](crates/dokk-cli/AGENTS.md) | `dokk` CLI |
| [`crates/dokk-server/AGENTS.md`](crates/dokk-server/AGENTS.md) | owned server |
| [`crates/dokk-local/AGENTS.md`](crates/dokk-local/AGENTS.md) | macOS-only tools |
| [`apple/AGENTS.md`](apple/AGENTS.md) | SwiftUI apps |
| [`web/AGENTS.md`](web/AGENTS.md) | Svelte web app |
| [`design/AGENTS.md`](design/AGENTS.md) | design tokens |

## Domain cards

Current cards for the Dokk-native agentic domains (contract slices under `docs/api/domains/`):

| Domain | Owns |
|---|---|
| [`docs/agents/agent.md`](docs/agents/agent.md) | server-owned turn loop, tool registry, session events |
| [`docs/agents/sessions.md`](docs/agents/sessions.md) | read-only session event-log HTTP surface |
| [`docs/agents/approvals.md`](docs/agents/approvals.md) | durable approvals: request, decide, cancel |
| [`docs/agents/mcp.md`](docs/agents/mcp.md) | managed MCP server registry |
| [`docs/agents/workspaces.md`](docs/agents/workspaces.md) | workspaces, ordered resources, session environments |
| [`docs/agents/workspace-files.md`](docs/agents/workspace-files.md) | read-only workspace file browser (list/stat/text/raw/search) |
| [`docs/agents/workspace-changes.md`](docs/agents/workspace-changes.md) | read-only workspace git changes + per-file diff |
| [`docs/agents/providers.md`](docs/agents/providers.md) | per-user model-agnostic provider connections (encrypted keys, discovery, resolution) |
| [`docs/agents/search.md`](docs/agents/search.md) | session search |
| [`docs/agents/compaction.md`](docs/agents/compaction.md) | non-destructive compaction records |
| [`docs/agents/aux-models.md`](docs/agents/aux-models.md) | per-task aux-model routing |
| [`docs/agents/forge.md`](docs/agents/forge.md) | Mac-local git/forge (contract only) |

The older `docs/agents/{chat-ui,demo-polish,ffi-streaming,live-verify}.md` files are historical lane packs unless a wave names them. Procedures live as skills in `.agents/skills/`; the binding rules are `_invariants.md`.

Project skills live in [`.agents/skills/`](.agents/skills/). Load them for Svelte, SwiftUI, UI chrome, card freshness, and code quality. Use `dokk-code-architecture` for modular, protocol-oriented, testable changes and `dokk-comment-killer` for deliberate comment cleanup. If a seam, path, or gate changes, update the nearest `AGENTS.md` in the same commit. `make agents-check` fails on missing cards or broken links.

## Always / ask / never

- Always: branch `feat|fix|chore|docs|refactor|test|build/<slug>`; run the gates for the tree you touched; keep comments on the keep-list (legal, foreign constraint, public API contract, issue/RFC link).
- Ask first: frozen files (R2), contract field additions, new seams, architecture changes.
- Never: commit to `main`; invent undocumented API fields; orchestrate tools/RAG/agents in a client; commit secrets; modify `vendor/`; add harness-specific agent files (`CLAUDE.md`, `.claude/`, `.cursorrules`, etc.).

## Comments

Keep-list only. Lane playbooks belong in these cards, not in module headers. Real public `# Errors` / `# Panics` / safety docs stay. Empty stub `# Errors` that only restate Always Unimplemented do not.
