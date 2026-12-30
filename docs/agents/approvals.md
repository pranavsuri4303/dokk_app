# approvals domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/approvals.json`](../api/domains/approvals.json).

Durable pending approvals for server-owned tool calls.

## Owns

- `crates/dokk-server/src/approvals/` — service, routes, DTOs, flow tests.
- `crates/dokk-server/src/store/approvals.rs` and `crates/dokk-server/src/infra/approvals_{pg,mocks,pg_tests}.rs`.
- `migrations/0005_agentic_core.sql` table `pending_approvals`; `docs/api/domains/approvals.json`.

## Endpoints

`GET /api/v1/approvals/pending` · `POST /api/v1/approvals/{id}/decide` · `DELETE /api/v1/approvals/{id}`.

## Behavior

- Requests expire after 10 minutes and emit `approval:request`; decisions emit `approval:decided`.
- `outcome` is `allowed-once` (stored as `allowed`) or `rejected`; decisions are single-use and owner-only, and re-deciding conflicts.
- Cancel withdraws a pending request. Client views are camelCase (`sessionId`, `toolName`, `createdAt`, `expiresAt`).

## Seams

- `ApprovalService` is called by the capability policy boundary (`Ask`) and by tools returning `ApprovalRequired`; ACP `session/request_permission` bridges in via the approval decision bus.
- `ApprovalStore` port; `RealtimeHandle` notices; ownership is enforced in the service because the port decision methods take no caller id.

## Gates

`cargo test -p dokk-server` · `make test-db` · `make check` · `make server-smoke`.

## Stop

- Single-use, expiry, and owner checks are security invariants; never move approval state to a client.
- State tokens, policy payloads, and secrets stay out of logs and fixtures (R9).
