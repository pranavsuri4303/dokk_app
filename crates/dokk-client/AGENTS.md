# dokk-client — Dokk client SDK

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](../../docs/agents/_invariants.md) > this file.

Typed REST + socket.io client for the Dokk wire contract (`dokk-server`; wire-compatible with the Open WebUI v0.14.3 floor). WASM-ready. No UniFFI.

## Read first

- `src/client.rs` — `DokkClient`
- `src/auth/` — PKCE, refresh, loopback
- `src/transport/` — `Transport` trait
- `src/completions/` — rule-3 request + SSE
- `src/socketio/` — native realtime
- `src/resources/chats.rs` — implemented resource exemplar
- `docs/api/domains/<domain>.json` via jq, never the aggregate whole

## Own

`src/resources/<domain>/**`, matching wire tests, `docs/api/domains/<domain>.json`.

## Never touch

`src/lib.rs`, `src/resources/mod.rs`, `Cargo.toml`, `dokk-core`, `apple/`, `vendor/`.

## Seams

- Layers: domain (`dokk-domain` re-exports) ← application (`client`, `resources`, `completions`) ← infrastructure (`transport`, `auth`, `socketio`, `mock`).
- DAG flatten lives in `dokk-domain`; this crate re-exports it.
- `sk-` keys are REST-only. Realtime takes session tokens.
- `session_id` is the socket.io sid, omitted when no socket exists, never fabricated.
- New resource: copy `src/resources/models.rs`. Stub: `src/resources/activity.rs`.
- Native-only code is `#[cfg(not(target_arch = "wasm32"))]`.

## Gates

```sh
cargo test -p dokk-client
cargo clippy -p dokk-client --all-targets -- -D warnings
cargo check -p dokk-client --target wasm32-unknown-unknown
make contract-check
make check
```

## Stop

- Frozen wiring or new dependency → integrator.
- Field not in the contract slice → do not invent it.
- Stubs return `DokkClientError::NotImplemented` naming the owner (R6). Never `todo!()`.

## Security

`#![forbid(unsafe_code)]`. Zero tokens in fixtures, errors, or logs (R9).
