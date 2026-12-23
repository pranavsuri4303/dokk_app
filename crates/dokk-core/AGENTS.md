# dokk-core — UniFFI boundary between Rust core and native SwiftUI

## Ownership

This crate owns the FFI surface that Swift consumes. It wraps `dokk-owui` types,
maps them to flat `Dokk<Name>` records (R5), and exposes them through
`DokkController`. Every domain lane (J3 `ffi-coder`) works here: one exported
`impl DokkController` block per domain file, all async work routed through the
`dispatch` seam.

## Key seams (read before starting)

- **`src/ffi/mod.rs`** — module declarations + the documented lane pattern (11 steps).
  Frozen after Phase 0 (R2): integrator-only.
- **`src/ffi/controller.rs`** — `DokkController` object: process-wide tokio runtime,
  `dispatch` seam, `OwuiClient` construction. Frozen (R2).
- **`src/ffi/records.rs`** — Flat records (`DokkChat`, `DokkMessage`, `DokkModel`).
  Timestamp fields name their unit (`_unix_s`, `_unix_ms`). Extend additively;
  names must be pre-declared in `docs/agents/_records.md`.
- **`src/ffi/error.rs`** — `DokkError` enum + vendor-verified `classify_auth_detail`
  mapping rules. Route-scoped detail matching, never blind 401→Auth.
- **`src/ffi/test_support.rs`** — Test helpers: `api_key_controller()`,
  `session_controller()`, shared `CHAT_UUID` / `SESSION_UUID` constants.
- **`src/lib.rs`** — Re-exports only; frozen (R2).

## Exemplar file paths for new domain work

- Implemented domain: `src/ffi/models.rs` (minimal, one method + mapper + test).
- R6 stub: `src/ffi/auths.rs` (single `Unimplemented` placeholder).
- Stub tests: `src/ffi/stub_tests.rs` asserts every stub names its owning lane.
- Record additions: `src/ffi/records.rs` (pre-declare name in `_records.md` first, R5).
- Error variants: `src/ffi/error.rs` (pre-declared variants only: NotFound, Conflict,
  Permission, Unimplemented; map from `OwuiError` via `classify_auth_detail`).

## Gates

```sh
source "$HOME/.cargo/env"
cargo test -p dokk-core                    # crate-specific tests
cargo clippy -p dokk-core -- -D warnings   # pedantic lint
make ffi                                   # rebuild XCFramework + bindings smoke
cargo fmt --all -- --check                 # from repo root
```

## Stop conditions

- **Frozen files (R2):** `src/lib.rs`, `src/ffi/mod.rs`, `src/ffi/controller.rs`,
  `Cargo.toml`, `uniffi.toml`. Message the integrator — never edit.
- **Flat types only (R5):** No `HashMap`, generics, async traits, or `dokk-owui`
  wire types in FFI signatures. Timestamp fields name their unit. Record names
  must be claimed in `docs/agents/_records.md` before adding.
- **No `todo!()` / `unimplemented!()`:** stubs return `DokkError::Unimplemented`
  with the owning lane named in the hint (R6).
- **Never call `block_on` inside `dispatch`:** deadlock risk. Use the pattern in
  `models.rs` — `self.dispatch(|client| async move { ... }).await`.
- **No secrets (R9):** tokens/keys never in records or error messages.