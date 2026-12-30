# dokk-local — macOS-only tools

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](../../docs/agents/_invariants.md) > this file.

Leaf crate: `gix` browsing, `portable-pty`, local Ollama. Empty shell off macOS.

## Read first

- `src/git.rs`
- `src/pty.rs`
- `src/ollama.rs`
- `src/error.rs`

## Own

`crates/dokk-local/src/**` and tests.

## Never touch

Other crates, UniFFI, `vendor/`. Do not add macOS-only deps to the workspace shared graph.

## Seams

- Every module is `#[cfg(target_os = "macos")]`.
- HTTP to Ollama uses rustls, never native-tls/openssl.
- FFI needs flat records from `dokk-core`; this crate exposes no UniFFI.

## Gates

```sh
cargo test -p dokk-local
cargo clippy -p dokk-local --all-targets -- -D warnings
make check
```

## Stop

- New dependency → integrator (`Cargo.toml` frozen).
- Cross-platform types leaking into `dokk-client` / `dokk-core` → stop.

## Security

No secrets, tokens, or machine-specific absolute paths in code or fixtures (R9).
