# dokk-domain — pure wire and chat-DAG types

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](../../docs/agents/_invariants.md) > this file.

Shared leaf imported by `dokk-client` and `dokk-server`. No sibling crate imports. WASM-clean.

## Read first

- `src/chats.rs` — DAG types + `flatten_thread`
- `src/error.rs` — `DokkClientError`
- `src/realtime/{envelope,events}.rs` — wire event shapes

## Own

`crates/dokk-domain/**` except `Cargo.toml` (integrator).

## Never touch

`dokk-client` transport/auth, `dokk-server`, UniFFI, `vendor/`.

## Seams

- DAG flatten stays here; `dokk-client` re-exports it.
- Message timestamps are Unix seconds; chat timestamps are Unix milliseconds. Convert explicitly.
- `rt_trait` stays in `dokk-client`; this crate owns envelope/event shapes only.

## Gates

```sh
cargo test -p dokk-domain
cargo clippy -p dokk-domain --all-targets -- -D warnings
cargo check -p dokk-domain --target wasm32-unknown-unknown
make check
```

## Stop

- Need a transport, auth, or platform dependency → wrong crate.
- Public type change that `dokk-client` re-exports → integrator wiring.
- Frozen: `Cargo.toml`, workspace `Cargo.toml`.

## Security

Zero secrets in types, errors, or tests (R9).
