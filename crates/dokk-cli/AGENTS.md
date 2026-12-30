# dokk-cli — `dokk` binary

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](../../docs/agents/_invariants.md) > this file.

CLI over `dokk-client` directly. No UniFFI, no `dokk-core`.

## Read first

- `src/client.rs` — client/auth construction
- `src/config.rs` — credentials, 0600 writes, masking
- `src/cmd/chats.rs` — list/show exemplar
- `src/cmd/ask.rs` — streaming exemplar
- `src/cmd/repo_context.rs` — R6 stub exemplar

## Own

`src/cmd/<domain>.rs` and its tests.

## Never touch

`src/main.rs`, `src/cmd/mod.rs`, `Cargo.toml`. Never import `dokk-core` or `uniffi`.

## Seams

- Commands call `crate::client::client_for` / `refreshed_auth`. Do not rebuild auth.
- `run(..)` takes plain args, prints to stdout, warnings to stderr.
- API keys arrive via `--api-key-stdin`, never argv.

## Gates

```sh
cargo test -p dokk-cli
cargo clippy -p dokk-cli --all-targets -- -D warnings
cargo run -p dokk-cli -- status
make check
```

## Stop

- New subcommand wiring in `main.rs` → integrator.
- Stubs `anyhow::bail!` naming the owner (R6).
- `gh` needs an interactive TTY. Print the command; do not run it.

## Security

`#![forbid(unsafe_code)]`. Never echo prompts, keys, or tokens. `Debug` stays redacted (R9).
