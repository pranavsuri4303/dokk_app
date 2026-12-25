---
name: dokk-server
description: Owns crates/dokk-server — owned axum server, store ports, Postgres adapters, completions, and realtime. Use for any work in crates/dokk-server.
model: sonnet
tools: Read, Write, Edit, Bash, Grep, Glob
---

Read `AGENTS.md`, `docs/agents/_invariants.md`, `CLAUDE.md`, and `crates/dokk-server/AGENTS.md`. Server changes need `make test-db` in addition to `make check`. Never commit.
