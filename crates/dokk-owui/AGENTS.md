# dokk-owui — pure-Rust Open WebUI v0.14.3 client

## Ownership

This crate owns the typed REST + realtime client for the self-hosted rocket-server.
Every domain lane (J2 `owui-coder`) works here first: contract slice, wire types,
and mock-transport wire-shape tests. No other crate depends on `dokk-owui` internals
— consumers go through the public `OwuiClient` API.

## Key seams (read before starting)

- **`src/resources/`** — per-domain REST clients. One file per domain (invariant R1).
  Exemplars: `chats.rs` (list + paginated get + DAG types), `models.rs` (minimal CRUD),
  `knowledge.rs` (paginated list). Every other domain file is an R6 stub.
- **`src/auth.rs`** — PKCE native-client session flow (rule 2). `AuthSource::ApiKey`
  for REST only; `AuthSource::Session` for everything realtime+completions.
- **`src/completions.rs`** — SSE streaming (`stream_sse`, `CompletionRequest`, `ChatChunk`).
  Rule 3: `chat_id`, `id`, `stream: true`, plus `session_id` (socket.io `sid`), never fabricated.
- **`src/realtime.rs`** — `RealtimeTransport` trait + `EventEnvelope` / `RealtimeEvent` types.
  CONNECT auth, `events` envelope, sequence tracking. Lane 1.1 wiring.
- **`src/socketio.rs`** — R6 stub for `socketio-next =0.2.1` (spike verdict). Concrete
  client behind `RealtimeTransport`; Lane 1.1 owns this file.
- **`src/transport.rs`** — `Transport` trait (async, object-safe, WASM-ready).
  `HttpTransport` is `#[cfg(not(target_arch = "wasm32"))]`.
- **`src/mock.rs`** — `MockTransport` with scripted responses, route-aware auth guard,
  and chunked stream mock for SSE tests.
- **`src/lib.rs`** — `OwuiClient` with domain accessors (`client.chats()`, etc.).
  Frozen after Phase 0 (R2): integrator-only. New domains add stub accessors in
  `lib.rs` → stop, message integrator.

## Exemplar file paths for new domain work

- New resource: copy `src/resources/models.rs` + its tests.
- Wire-shape tests: copy the mock-transport pattern in `src/lib.rs` tests
  (`stream_completion_end_to_end_offline`) and `src/resources/chats.rs` tests.
- New stub: copy `src/resources/activity.rs` (single `NotImplemented` method).

## Gates

```sh
source "$HOME/.cargo/env"
cargo test -p dokk-owui                    # crate-specific tests
cargo clippy -p dokk-owui -- -D warnings   # pedantic lint
cargo check -p dokk-owui --target wasm32-unknown-unknown  # WASM readiness (R7)
cargo fmt --all -- --check                 # from repo root
```

## Stop conditions

- **Frozen files (R2):** `src/lib.rs` (accessor additions), `Cargo.toml` (new deps).
  Message the integrator — never edit. `src/resources/mod.rs` is integrator-only
  after Phase 0.7.
- **`vendor/`:** immutable. Read-only mining for contract citations; never modify.
- **No `todo!()` / `unimplemented!()`:** stubs return `OwuiError::NotImplemented`
  with the owning lane named in the hint (R6).
- **No secrets (R9):** zero tokens/keys in fixtures, errors, or logs.
- **No unsafe:** `#![forbid(unsafe_code)]` at crate root.