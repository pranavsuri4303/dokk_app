# mcp domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/mcp.json`](../api/domains/mcp.json).

Managed MCP server registry; REST CRUD and the live runtime belong to this one domain.

## Owns

- `crates/dokk-server/src/mcp/` — service, routes, DTOs, flow tests.
- `crates/dokk-server/src/store/mcp.rs`, `crates/dokk-server/src/infra/mcp_{pg,mocks,pg_tests}.rs`.
- `migrations/0006_capabilities.sql` table `mcp_servers`; `docs/api/domains/mcp.json`.

## Endpoints

`/api/v1/mcp/servers` (`GET`, `POST`) · `/{id}` (`GET`, `DELETE`) · `/{id}/update` · `/{id}/connect` · `/{id}/disconnect` · `/{id}/restart` · `/{id}/status` · `/{id}/tools`.

## Behavior and current boundary

- Persists managed server config; names are unique per user; `stdio` requires a command and rejects a URL, `streamable-http` requires a URL and rejects stdio fields.
- `connect`/`disconnect` toggle `enabled`; status reports `connecting` for enabled rows and `disabled` otherwise; `restart` returns the row; `/tools` returns an empty list.
- Not yet implemented: live stdio/streamable-HTTP client, reconnect with atomic swap, real status union, and `mcp__<server>__<tool>` discovery/registration into the tool registry.

## Seams

- `McpServerStore` port; the live client is expected to register discovered tools through the agent `ToolRegistry` (R8: discovery is read-only; execution stays server-side).
- `env`/`args`/`config` are persisted and currently returned in the server view; they must never reach FFI records or logs (R9).

## Gates

`cargo test -p dokk-server` · `make test-db` · `make check` · `make server-smoke`.

## Stop

- Do not add client-side MCP execution or route tools through a client (R8).
- New transports or status fields require contract updates; migration changes are forward-only.
