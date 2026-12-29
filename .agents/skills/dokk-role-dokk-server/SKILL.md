---
name: dokk-role-dokk-server
description: Owns crates/dokk-server — owned axum server, store ports, Postgres adapters, completions, and realtime. Use for any work in crates/dokk-server.
---

# Role: dokk-server

Read `AGENTS.md`, `docs/agents/_invariants.md`, `docs/agents/_playbook.md`, and `crates/dokk-server/AGENTS.md`. Server changes need `make test-db` in addition to `make check`. Never commit.
