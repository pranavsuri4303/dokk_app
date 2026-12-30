# agent domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/agent.json`](../api/domains/agent.json).

Server-owned turn loop (rules 3/5, R8). The loop has no HTTP routes of its own; it runs inside `/api/chat/completions`.

## Owns

- `crates/dokk-server/src/agent/` — `backend.rs` (`AgentBackend` turn seam + `BackendSelection`), `capability.rs` (capability registry + approval policy), `loop.rs` (bounded turn→step loop), `tool.rs` (`Tool` trait + `ToolRegistry`), `rag.rs` (knowledge context assembly).
- `crates/dokk-server/src/store/session_events.rs` and `crates/dokk-server/src/infra/session_events_{pg,mocks,pg_tests}.rs` — append-only event log port and adapters.
- `migrations/0005_agentic_core.sql` table `session_events`; `docs/api/domains/agent.json`.

## Behavior

- Turn → up to `MAX_STEPS` (4) model steps: stream deltas, accumulate tool calls, execute through the registry, feed results back.
- The first stream is pre-flighted before any step; failures surface as a distinct `LoopError`.
- Turns append durable session events; the log is append-only and model history is derived from it, never mutated.
- Tools carry a JSON schema, execute server-side under `ToolContext` (user, session, message, requester sid), and return canonical JSON plus model text. The capability registry's approval policy is consulted before execution; `Ask` routes through the approvals domain, `Deny` returns a blocked result, and `Auto` runs.
- RAG resolves the model's knowledge ids and injects `retrieve()` context before the turn; retrieval misses never fail the turn.

## Seams

- Provider seam (`crates/dokk-server/src/completions/providers/`) supplies tool schemas and streaming tool-call parsing (OpenAI + Ollama + offline demo).
- **`AgentBackend` seam** (`agent/backend.rs`): one turn-executing interface implemented by the native provider loop and the ACP session. `completions/routes.rs` resolves a `BackendSelection` once (`acp_agent_for_model` → ACP, else native) and hands off through one shared executor in `completions/stream.rs`. Both backends feed the same `EventLogStore` + `ApprovalService`; `session_id = chat_id` (never fabricated).
- **Capability registry** (`agent/capability.rs`): model-facing capabilities carry `name`/`source`/`schema`/`policy` and are inspectable without executing. Native + MCP tools register through `ToolRegistry`.
- ACP connector (`crates/dokk-server/src/acp/`) drives external ACP agents (Claude Code, Codex, …) over stdio JSON-RPC as additional backends; `session/request_permission` bridges into the approvals domain via the approval decision bus.
- `EventLogStore`, `ApprovalService`, `RealtimeEmit`; invoked from `completions/routes.rs`.
- The contract slice is schema-only (`paths` empty by design).

## Capability approval policy

The loop's `execute_tool` resolves an effective policy per tool before executing.

| Policy | Meaning |
|---|---|
| `Auto` | Run without asking. |
| `Ask` | Create a durable approval (`ApprovalService::request`) and return `AwaitingApproval`. |
| `Deny` | Never execute; the turn receives a blocked tool result. |

Defaults: native tools `Auto` (opt into `Ask`/`Deny` by overriding `Tool::policy`); MCP tools `Ask` under `Supervised`/`AutoAcceptEdits` and `Auto` under `Auto`/`FullAccess` (mirrors ACP `PermissionMode::resolve` levels). `Deny` is reserved for explicit opt-in.

## Gates

`cargo test -p dokk-server` · `make test-db` (PG event-log tests) · `make check` · `make server-smoke`.

## Stop

- Do not add client-side orchestration or execute-tool endpoints (R8, rule 5).
- Event/schema changes are forward-only migrations; new SSE or tool shapes need contract and citation updates.
- Never fabricate `session_id` (rule 3).
