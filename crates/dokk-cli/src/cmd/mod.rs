//! CLI commands, one file per domain (invariant R1).
//!
//! Each command module exposes `pub async fn run(..) -> anyhow::Result<()>`
//! taking plain arguments (no clap types), printing results to stdout and
//! warnings to stderr. Shared client/auth construction lives in
//! [`crate::client`]; credential persistence and masking in [`crate::config`].
//!
//! ## How a domain lane adds a command (the pattern every lane copies)
//!
//! 1. **Own the file.** Create `cmd/<domain>.rs` (R1) with a `run` function
//!    following `models.rs` (the minimal exemplar): build the client via
//!    `crate::client::client_for`, call the `dokk-client` domain accessor
//!    (`client.<domain>()`), print. Never re-implement auth or session
//!    refresh, and never import `dokk-core`/uniffi — the CLI consumes
//!    `dokk-client` directly (SPEC.md).
//! 2. **Ask the integrator to wire it (R2).** `main.rs` (the clap `Command`
//!    variant, its redacted `Debug` arm, and the dispatch match) and this
//!    `mod.rs` (the `mod` declaration) are frozen shared files after Phase 0
//!    — integrator-only. The lane requests the edit; it never makes it.
//!    There is deliberately no registry macro (P7): the dispatch match in
//!    `main.rs` is the registry.
//! 3. **Secrets (R9).** Never echo keys, tokens, or prompt text; mask via
//!    `crate::config::mask_key` / `masked_auth`. API keys arrive via
//!    `--api-key-stdin`, never argv (A10).
//! 4. **Stubs (R6).** Unbuilt commands return an error naming the owning
//!    phase/lane (see `repo_context.rs`); never `todo!()` / `unimplemented!()`.
//! 5. **Tests alongside.** Unit-test command logic in the same file; clap
//!    parse/help/redaction tests live with the `Command` enum in `main.rs`.

pub mod ask;
pub mod chats;
pub mod login;
pub mod models;
pub mod repo_context;
pub mod status;
pub mod verify;
