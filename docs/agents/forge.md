# forge domain (Mac-local)

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > [`crates/dokk-local/AGENTS.md`](../../crates/dokk-local/AGENTS.md).
Contract slice: [`docs/api/domains/forge.json`](../api/domains/forge.json).

Mac-local git/forge surface: checkout facts, remotes, upstream/ahead-behind, GitHub URL recognition, and session worktrees.

## Status and ownership

- Contract slice only; no server routes (`paths` intentionally empty) and no implementation yet.
- Intended owner: `crates/dokk-local/src/git/`, exposed as flat FFI records (for example `DokkGitRemote`, reserved in `_records.md`) and the `dokk` CLI.

## Contract constraints

- Remote URLs are accepted in http(s), ssh, git, and scp-like forms; owner/repo are validated before inlining into requests; credentials are stripped from records (R9).
- Remotes are ordered upstream-first, then origin, then listed order for code-host recognition.
- Git reads are non-mutating with a scrubbed environment (selector vars cleared, prompts disabled, optional locks off, no lazy fetch, `LC_ALL=C`); no hooks or index refresh writes.
- Worktree creation checks out a new branch from a local commit, branch, or tag and refuses existing branches/paths and execution-host generation.
- Ahead/behind values are commit counts, not timestamps.

## Seams

- `dokk-local` reads git without touching `dokk-server`; flat records cross UniFFI only (R5). Design-reference citations live in the slice.

## Gates

`make contract-check` · `make citations-check`; `cargo test -p dokk-local` · `make ffi` · `swift test` when the lane lands.

## Stop

- Never add server REST routes for forge; git stays Mac-local.
- Never place wire types across UniFFI or leak credentials into URLs or records.
