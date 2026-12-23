# dokk-cli — first-class CLI for the Dokk / Open WebUI core

## Ownership

This crate owns the `dokk` binary and all CLI command implementations. It consumes
`dokk-owui` directly (no UniFFI), building `OwuiClient` through the shared
`client.rs` seam. Domain lanes (J4 `cli-coder`) add one `cmd/<domain>.rs` file each.

## Key seams (read before starting)

- **`src/client.rs`** — shared client/auth construction for every command.
  `client_for(server, dir, creds, env_api_key)` builds the `OwuiClient`;
  `refreshed_auth` handles session refresh + atomic persistence. Domain commands
  call these instead of re-implementing auth (rule 2).
- **`src/config.rs`** — `Credentials` (optional API key + session), `DEFAULT_SERVER`
  constant, `resolve_server` / `resolve_auth`, secure 0600 atomic file writes,
  `mask_key` for safe display. Read-only for domain lanes.
- **`src/cmd/mod.rs`** — documentation of the lane command pattern. Frozen after
  Phase 0 (R2): integrator-only.
- **`src/main.rs`** — clap `Cli` / `Command` definitions, redacted `Debug`, dispatch
  match. Frozen after Phase 0 (R2): integrator-only. The lane requests wiring here;
  it never makes the edit.
- **`src/cmd/chats.rs`** — exemplar command: build client, call domain accessor,
  print. Has both list and detail sub-operations.
- **`src/cmd/ask.rs`** — exemplar for streaming: `stream_completion`, iterate chunks,
  print deltas. Requires PKCE session (rule 2 gate before transport call).
- **`src/cmd/repo_context.rs`** — R6 stub pattern: returns unimplemented error
  naming the owning phase (Phase 3 / M4). Use this pattern for any unbuilt command.

## Exemplar file paths for new domain work

- Simple list: copy `src/cmd/models.rs`.
- Detail/show with arguments: copy `src/cmd/chats.rs`.
- Streaming: copy `src/cmd/ask.rs`.
- R6 stub: copy `src/cmd/repo_context.rs`.
- Parse tests: `src/main.rs` tests (clap parse + help + redaction); ask integrator to wire.

## Gates

```sh
source "$HOME/.cargo/env"
cargo test -p dokk-cli                    # crate-specific tests (parse + client tests)
cargo clippy -p dokk-cli -- -D warnings   # pedantic lint
cargo run -p dokk-cli -- status           # smoke: should print status
cargo fmt --all -- --check                # from repo root
```

## Stop conditions

- **Frozen files (R2):** `src/main.rs`, `src/cmd/mod.rs`, `Cargo.toml`. Message the
  integrator to wire new commands; never edit these directly.
- **No `todo!()` / `unimplemented!()`:** stubs return `anyhow::bail!("...":
  implemented by <phase>/<lane>")` (R6). See `repo_context.rs` for the pattern.
- **No secrets (R9):** never echo prompt text, API keys, or tokens to stdout/stderr.
  `Debug` impls are manually redacted (`main.rs`); use `mask_key` for display.
- **`#![forbid(unsafe_code)]`** at crate root.
- **Never import `dokk-core` / `uniffi`:** the CLI talks to `dokk-owui` directly.
- **Never `gh`** — it requires a TTY (1Password). Print the command for the user.