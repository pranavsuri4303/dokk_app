# Dokk

Open-source AI workspace: owned Rust server, Postgres, web, Apple apps, CLI, shared Rust core. Open WebUI v0.14.3 is the behavioral reference, not a runtime dependency.

This file is the harness-agnostic entry. Closest nested `AGENTS.md` wins for local ownership. Explicit user instructions override both.

## Read first

1. [`docs/agents/_invariants.md`](docs/agents/_invariants.md) — P1–P7, R1–R9, contract summary, git, gates
2. [`CLAUDE.md`](CLAUDE.md) — five API contract rules and operator git/checkpoint rules
3. Nearest crate/app `AGENTS.md`
4. [`docs/architecture.md`](docs/architecture.md) when the change crosses crates

Do not paste those rules into crate cards or source comments.

## Commands

```sh
source "$HOME/.cargo/env"   # if cargo is missing
make check                  # fmt, clippy, tests, contract, secrets, ratchets (includes swift-lint)
make check-linux            # same gate without swift-lint; what Linux CI runs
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
| [`crates/dokk-owui/AGENTS.md`](crates/dokk-owui/AGENTS.md) | OWUI-compatible client |
| [`crates/dokk-core/AGENTS.md`](crates/dokk-core/AGENTS.md) | UniFFI boundary |
| [`crates/dokk-cli/AGENTS.md`](crates/dokk-cli/AGENTS.md) | `dokk` CLI |
| [`crates/dokk-server/AGENTS.md`](crates/dokk-server/AGENTS.md) | owned server |
| [`crates/dokk-local/AGENTS.md`](crates/dokk-local/AGENTS.md) | macOS-only tools |
| [`apple/AGENTS.md`](apple/AGENTS.md) | SwiftUI apps |
| [`web/AGENTS.md`](web/AGENTS.md) | Svelte web app |
| [`design/AGENTS.md`](design/AGENTS.md) | design tokens |

Lane packs in `docs/agents/*.md` are historical unless a wave names them. Procedures that used to live only in `.claude/commands/` are still there as Claude adapters; the binding rules are `_invariants.md`.

Project skills live in [`.agents/skills/`](.agents/skills/). Load them for Svelte, SwiftUI, UI chrome, and card freshness. If a seam, path, or gate changes, update the nearest `AGENTS.md` in the same commit. `make agents-check` fails on missing cards or broken links.

## Always / ask / never

- Always: branch `feat|fix|chore|docs|refactor|test|build/<slug>`; run the gates for the tree you touched; keep comments on the keep-list (legal, foreign constraint, public API contract, issue/RFC link).
- Ask first: frozen files (R2), contract field additions, new seams, architecture changes.
- Never: commit to `main`; invent undocumented API fields; orchestrate tools/RAG/agents in a client; commit secrets; modify `vendor/`.

## Comments

Keep-list only. Lane playbooks belong in these cards, not in module headers. Real public `# Errors` / `# Panics` / safety docs stay. Empty stub `# Errors` that only restate Always Unimplemented do not.
