# dokk-core — UniFFI boundary

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](../../docs/agents/_invariants.md) > this file.

Maps `dokk-client` into flat `Dokk*` records for Swift. Wire types never cross this boundary.

## Read first

- `src/ffi/controller.rs` — runtime + `dispatch`
- `src/ffi/records.rs` — flat records
- `src/ffi/error.rs` — `DokkError` mapping
- `src/ffi/models.rs` — implemented exemplar
- `docs/agents/_records.md` — pre-declared record names

## Own

`src/ffi/<domain>.rs` and its tests.

## Never touch

`src/lib.rs`, `src/ffi/mod.rs`, `src/ffi/controller.rs`, `src/ffi/records.rs` without a pre-declared name, `Cargo.toml`, `uniffi.toml`.

## Seams

- One `#[uniffi::export] impl DokkController` block per domain file.
- Async work goes through `self.dispatch`. Never `block_on` inside the runtime.
- Flat types only: no HashMap, generics, async traits, or `dokk-client` types in signatures.
- Timestamp fields name their unit (`_unix_s`, `_unix_ms`).
- Stub: `src/ffi/activity.rs`. Tests: `src/ffi/stub_tests.rs`.

## Gates

```sh
cargo test -p dokk-core
cargo clippy -p dokk-core --all-targets -- -D warnings
make ffi
make check
```

## Stop

- Record name missing from `_records.md` → declare it first (R5).
- Frozen files → integrator.
- Stubs return `DokkError::Unimplemented { hint }` (R6).

## Security

Tokens never appear in records or errors (R9). UniFFI `unsafe` stays denied unless a scaffolding exception is justified inline.
