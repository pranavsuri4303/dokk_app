# aux-models domain

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.
Contract slice: [`docs/api/domains/aux-models.json`](../api/domains/aux-models.json).

Per-task auxiliary-model routing (title, compaction, translation, report, review).

## Owns

- `crates/dokk-server/src/aux_models/` — service, catalog, resolver, routes, DTOs, flow tests.
- `crates/dokk-server/src/store/aux_models.rs`, `crates/dokk-server/src/infra/aux_models_{pg,mocks,pg_tests}.rs`.
- `migrations/0006_capabilities.sql` table `aux_model_prefs`; `docs/api/domains/aux-models.json`.

## Endpoints

`GET /api/v1/aux-models` · `PUT /api/v1/aux-models/{task}` (response shapes unchanged).

## Behavior and current boundary

- Tasks: `session-title`, `timeline-report`, `translation`, `auto-review`, `compaction`; each has a declared default source and effort policy.
- Resolution order: per-user preference → declared task default → shared config `auxiliary.default`; `automatic` selects the first listed candidate for route projection.
- Catalog validation on PUT (local, no network): an exact `{provider, model}` route must resolve to a global model or one the caller owns — `model` matches model id, `base_model_id`, or a provider-prefixed base suffix (`ollama:`/`demo:`/`acp:`). Unknown or foreign models are 404, unknown task ids 400. `provider` is a route label (the model table has no provider column).
- Effort validation: `lowest` and `inherit` are always valid policies; explicit ids must be advertised by the selected model at `meta.reasoning.efforts` (ascending), else provider defaults (`low`/`medium`/`high` for openai/ollama; none for demo/acp), else 400 `UNSUPPORTED_REASONING_EFFORT`. Symbolic `primary`/`auxiliary`/omitted routes validate against the known shared target or the canonical `low`/`medium`/`high` set at save time.
- Consumer resolver: `AuxModelService::resolve_route(user_id, task, primary: Option<&ModelRecord>) -> ResolvedAuxModel` (`task`, `model`, `reasoning_effort`, `model_id`, `effort`, `used_fallback`); it never errors for a missing route or catalog. Fallback: configured target in catalog → conversation primary → first available catalog model (listing order) → symbolic with `model_id: None`. `effort`: `lowest` → first advertised; `inherit` → shared effort if advertised; explicit → itself if advertised, else the task's default policy.
- `AuxModelService::with_catalog(store, configs, models)` is the constructor (also used by `routes.rs` and the compaction summarizer): it enables PUT validation and catalog resolution.
- Not yet implemented: live provider-catalog listing (`isModelInCatalog` against adapters); loop/compaction consumption (wiring only).

## Integrator wiring hook

1. `completions/routes.rs::chat_completions`, after `resolve_model` (line 57): build `AuxModelService::with_catalog(state.stores.aux_models.clone(), state.stores.configs.clone(), state.stores.models.clone())` and call `resolve_route(auth.user_id, <task>, Some(&model)).await?`; use `resolved.model_id` and `resolved.effort`.
2. `compaction/summarizer.rs::Summarizer::resolve` (already wired by S5): call `resolve_route(user_id, AuxModelTask::Compaction, None)` and use `model_id`/`effort` (effort is not yet forwarded to `ProviderRequest`).
3. Constructor is `AuxModelService::with_catalog(store, configs, models)`; `resolve`/`list`/GET/PUT shapes are unchanged.
4. S6 did not edit `src/agent/**` or `src/compaction/**`.

## Seams

- `AuxModelStore` + `ConfigStore` + `ModelStore`.

## Gates

`cargo test -p dokk-server` · `make test-db` · `make check` · `make server-smoke`.

## Stop

- Do not call a provider from this domain; it only validates, resolves, and persists routes.
- New tasks or effort policies require contract updates.
