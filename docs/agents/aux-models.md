# aux-models domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/aux-models.json`](../api/domains/aux-models.json).

Per-task auxiliary-model routing (title, compaction, translation, report, review).

## Owns

- `crates/dokk-server/src/aux_models/` — service, routes, DTOs, flow tests.
- `crates/dokk-server/src/store/aux_models.rs`, `crates/dokk-server/src/infra/aux_models_{pg,mocks,pg_tests}.rs`.
- `migrations/0006_capabilities.sql` table `aux_model_prefs`; `docs/api/domains/aux-models.json`.

## Endpoints

`GET /api/v1/aux-models` · `PUT /api/v1/aux-models/{task}`.

## Behavior and current boundary

- Tasks: `session-title`, `timeline-report`, `translation`, `auto-review`, `compaction`; each has a declared default source and effort policy.
- Resolution order: per-user preference → declared task default → shared config `auxiliary.default`; `automatic` selects the first listed candidate.
- Persists the effective route and effort; absent fields follow the task's declared policy.
- Not yet implemented: live provider-catalog validation and per-model reasoning-effort rejection (`UNSUPPORTED_REASONING_EFFORT`). Routing is not yet consumed by the agent loop or compaction.

## Seams

- `AuxModelStore` + `ConfigStore`.

## Gates

`cargo test -p dokk-server` · `make test-db` · `make check` · `make server-smoke`.

## Stop

- Do not call a provider from this domain; it only resolves and persists routes.
- New tasks or effort policies require contract updates.
