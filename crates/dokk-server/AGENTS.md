# dokk-server — owned axum server

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](../../docs/agents/_invariants.md) > this file.

Owns HTTP, PKCE, persistence ports, Postgres adapters, completions, and realtime. Imports `dokk-domain`, never `dokk-client`.

## Read first

- `src/app.rs` — `build_router` + `StoreSet`
- `src/store/<domain>.rs` — port trait
- `src/infra/<domain>_pg.rs` — Postgres adapter
- `docs/api/domains/<domain>.json`
- `docs/agents/<domain>.md` — current card for each Dokk-native agentic domain
- `docs/plans/server-port.md` — wave ownership

## Own

`src/<domain>/**`, `src/store/<domain>.rs`, `src/infra/<domain>_{pg,mocks,rows}.rs`, `docs/api/domains/<domain>.json`.

## Never touch

`src/app.rs`, `src/app_routes.rs`, `src/main.rs`, `src/config.rs`, `src/lib.rs`, every `mod.rs`, `Cargo.toml`, `migrations/` without an integrator migration lane.

## Seams

- Handlers depend on store ports. Tests use mock stores + `tower::ServiceExt::oneshot`.
- PG tests use `require_db!` and `DOKK_TEST_DATABASE_URL`.
- Completions persist through `ChatStore` and emit through `RealtimeHandle`.
- Contract slice first. Never invent fields.

## Gates

```sh
cargo test -p dokk-server
make test-db          # requires make db-up
make check
make server-smoke     # when the HTTP/auth flow changed
make restore-drill    # when migrations or the backup scripts changed
```

`make check` alone is not the server merge bar.

## Stop

- Router mount or `StoreSet` field → integrator.
- Schema change → new forward-only migration, never edit a landed file.
- Flow tests required: happy path plus replay/expiry/ownership negatives.

## Security

`#![forbid(unsafe_code)]`. JWT secrets, cookies, and tokens stay out of logs and fixtures (R9). `DOKK_ENV_FILE` must be 0600.
