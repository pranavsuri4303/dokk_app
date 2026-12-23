# dokk-local — macOS-only local power tools (`#[cfg(target_os = "macos")]`)

## Ownership

This crate owns Mac-native tools that exist only in the app: local git repo
browsing via `gix`, a native PTY terminal via `portable-pty`, and direct Ollama
offline fallback. `dokk-local` is macOS-only by design — every module is gated
behind `cfg(target_os = "macos")`, so the crate compiles as an empty shell on
other targets.

## Key seams (read before starting)

- **`src/git.rs`** — `RepoBrowser` wrapping `gix` 0.73. `open(path)`,
  `status()` (→ `Result<Vec<FileStatus>, LocalError>`), `branches()`,
  `log(limit)`, `diff_worktree(path)`. Owned by Phase 3 (M3/M4).
- **`src/pty.rs`** — `PtySession` wrapping `portable-pty` 0.9. `spawn(...)`,
  `resize(cols, rows)`, `read(buf)` / `write(bytes)`, `try_wait()`
  (→ `Result<Option<ExitStatus>, LocalError>`), `kill()`. Owned by
  Phase 3 PTY terminal UI lane.
- **`src/ollama.rs`** — `OllamaClient` at `http://localhost:11434`. `list_models()`,
  `chat_stream()`, SSE chunk parsing. Used as fallback when rocket-server is
  unreachable (Phase 3 M3/M4).
- **`src/error.rs`** — `LocalError`: Io, Git, Pty, Ollama variants.
- **`tests/pty_echo.rs`** — PTY integration test (env-gated, requires macOS + TTY).

## Exemplar file paths for new domain work

- New local tool module: copy `src/ollama.rs` pattern (struct with async methods
  behind `cfg(target_os = "macos")`).
- Integration tests: `tests/` directory, env-gated with explicit skip.
- FFI wiring (Phase 3): add flat record types to `dokk-core` via integrator
  (dokk-local never exposes its own FFI — it feeds through dokk-core's flat
  types, per P3).

## Gates

```sh
source "$HOME/.cargo/env"
cargo test -p dokk-local                    # unit tests (PTY integration test env-gated)
cargo clippy -p dokk-local -- -D warnings   # pedantic lint
cargo fmt --all -- --check                  # from repo root
```

## Stop conditions

- **Mac-only by design:** every module is `#[cfg(target_os = "macos")]`. Never add
  cross-platform deps or leak macOS types into `dokk-owui` or `dokk-core` internals.
- **No `todo!()` / `unimplemented!()`:** stubs return `LocalError` (R6).
- **No secrets (R9):** never hardcode paths, keys, or tokens.
- **Frozen files (R2):** `Cargo.toml` (deps). Message the integrator for new
  crate dependencies.
- **Never depend on `dokk-owui` internals:** `dokk-local` is a leaf crate consumed
  by `dokk-core` / CLI at the application layer, not a peer of the OWUI client.