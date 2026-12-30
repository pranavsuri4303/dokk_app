# mcp domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/mcp.json`](../api/domains/mcp.json).

Managed MCP server registry; REST CRUD and the live runtime belong to this one domain.

## Owns

- `crates/dokk-server/src/mcp/` — `service.rs`/`routes.rs`/`types.rs` (CRUD + lifecycle), `runtime.rs` (process-wide live fleet: per-server connection task, status union, reconnect/backoff), `tools.rs` (`mcp__<server>__<tool>` naming + `McpToolProvider` into the agent `ToolRegistry`), `client/` (`jsonrpc.rs`, `session.rs`, `stdio.rs`, `http.rs`), flow tests.
- `crates/dokk-server/src/store/mcp.rs`, `crates/dokk-server/src/infra/mcp_{pg,mocks,pg_tests}.rs`.
- `migrations/0006_capabilities.sql` table `mcp_servers`; `docs/api/domains/mcp.json`.

## Endpoints

`/api/v1/mcp/servers` (`GET`, `POST`) · `/{id}` (`GET`, `DELETE`) · `/{id}/update` · `/{id}/connect` · `/{id}/disconnect` · `/{id}/restart` · `/{id}/status` · `/{id}/tools`.

## Behavior and current boundary

- Persists managed server config; names are unique per user; `stdio` requires a command and rejects a URL, `streamable-http` requires a URL and rejects stdio fields.
- Live client: stdio spawns command/args/env/cwd and speaks newline-delimited JSON-RPC 2.0 (drains stderr, kills the child on close/drop); streamable-HTTP POSTs JSON-RPC and accepts JSON or SSE. Handshake is `initialize` → `notifications/initialized` → `tools/list` → `tools/call`.
- Runtime: a process-wide `McpRuntime` (`runtime::global()`) keys live instances by server id and runs one background connection loop per server with exponential backoff (default max 10 attempts, base 500ms, cap 30s); status is the contract union (`connecting`/`connected`/`reconnecting`/`failed`/`disabled` + `attempt`/`maxAttempts`/`nextRetryAtMs`/`lastError`/`toolCount`/`connectedAt`). `connect`/`disconnect`/`restart`/`update`/`delete` mount, unmount, or replace the live instance.
- `/status` returns the real runtime status; `/tools` returns discovered tools (`name`, `publicName`, description, input/output schemas) for a connected server and 409 when no live connection exists.
- Tools: `McpToolProvider::register_all` registers connected servers' tools into the agent `ToolRegistry` (and thus the capability registry) as `mcp__<server>__<tool>` (deterministic 12-hex suffix when sanitising/truncating changes the name) with source `Mcp` and declared policy `Ask`. The effective policy is `Ask` under `Supervised`/`AutoAcceptEdits` and `Auto` under `Auto`/`FullAccess` (see `docs/agents/agent.md`). The completions route lazily mounts the user's enabled servers before a turn and registers their tools for Dokk's own loop; execution stays server-side via `tools/call`.
- Not yet implemented: boot-time reconcile (mount is lazy on first turn), atomic tool-generation swap (tools are re-registered per turn), per-user runtime isolation (keyed by server UUID; HTTP ownership stays per-user), on-demand/probe tools, MCP resources/prompts, and MCP over ACP/remote hosts.

## Seams

- `McpServerStore` port; `McpRuntime` (`runtime::global()`); `McpToolProvider` registers into the agent `ToolRegistry`; `McpTransport`/`TransportFactory` + `McpSession` for the wire. R8: discovery is read-only; execution stays server-side.
- `env`/`args`/`config` are persisted and currently returned in the server view; they must never reach FFI records or logs (R9).

## Gates

`cargo test -p dokk-server` · `make test-db` · `make check` · `make server-smoke`.

## Stop

- Do not add client-side MCP execution or route tools through a client (R8).
- New transports or status fields require contract updates; migration changes are forward-only.
