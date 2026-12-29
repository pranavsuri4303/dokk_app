# Lane 1.6 pack — live verification (live-verify)

Plan §4 lane 1.6. Tier T2. Merge order: first of the remaining wedge lanes.
Server: `https://rocket-server.falcon-lydian.ts.net:8443/` (OWUI v0.14.3,
Tailscale tailnet falcon-lydian ONLY). A PKCE session is already stored on
this machine (`dokk login` done 2026-12-23) — reuse it; re-login only if
refresh fails. If the server is unreachable: report explicit SKIP with the
probe output; NEVER fabricate live evidence.

## Mission

1. `dokk verify` (stub scaffolded + registered by integrator in
   `cmd/verify.rs` / `main.rs`): live suite printing one PASS/FAIL/SKIP line
   per probe — session refresh, models list, chats list, ask SSE round-trip,
   socket round-trip.
2. **Refresh verification**: clock-injectable unit tests (owui auth already
   has seams) + an accelerated manual procedure — NOT a 15-min wall wait.
3. **Socket round-trip (TD-4 primary)**: build `SocketIoRealtime` (owui,
   merged), connect with the session token, take its **sid**, send a
   completion with `session_id=sid` via `CompletionRequest::agentic`, observe
   deltas over `events:chat`. Then REST fallback comparison: capture what
   `stream_sse` actually yields on the new-chat path (TD-4: server persisted
   the reply but CLI printed no deltas — find where they go).
4. Capture **scrubbed** fixtures (R9 checklist: tokens, emails, names, chat
   content, titles, paths, avatars, server URLs) into
   `crates/dokk-owui/tests/fixtures/live/`.
5. Record live evidence as `x-dokk-note` additions in the relevant slices
   (models trailing-slash behavior, expiry units, REST-vs-socket delta
   routing) — notes only, cite the observation date; vendor citations stay.

## Owned files (R1 + lane-declared)

- `crates/dokk-cli/src/cmd/verify.rs` (+ its tests).
- `crates/dokk-owui/tests/fixtures/live/**` (NEW dir, lane-declared).
- `x-dokk-note` additions in `docs/api/domains/{models,completions,auths,realtime}.json`.
- Live-capture scratch: `$CLAUDE_JOB_DIR/tmp` or worktree-local, never committed raw.

## Frozen → escalate (R2)

`main.rs` (Verify already wired — ask for arg changes), `cmd/mod.rs`,
`Cargo.toml`s, `scripts/**`, other lanes' resource files (1.4 owns FFI
streaming in parallel — consume owui directly, do NOT touch dokk-core).

## Read first

- `docs/agents/_invariants.md`, `crates/dokk-cli/AGENTS.md`,
  `.agents/skills/dokk-port-domain/SKILL.md` (cli layer).
- Exemplars: `cmd/ask.rs` (new-chat path + SSE), `cmd/status.rs` (client
  construction), `owui/tests/realtime_fixture.rs` (env-gated fixture pattern),
  `docs/api/domains/realtime.json` (events envelope variants).
- TD-4 entry in `docs/tech-debt.md`; retro incident 5 (ask 404 root cause).

## Gates

`make check`; live probes via `cargo run -p dokk-cli -- verify` (and direct
`ask`/`models`/`chats` calls). Fixture additions pass `scripts/secret-scan.sh`
+ manual R9 scrub review. Env-gated tests SKIP explicitly when offline.

## Traps

- `session_id` = socket sid, never the PKCE session id, never fabricated.
- New chat: `parent_id:null`, `chat_id` OMITTED (vendor main.py:1238+);
  existing chat: always `chat_id`. 401-for-unknown-chat is vendor behavior.
- Zero secrets in argv/logs/fixtures (R9); redact before writing anything.
- Timestamps: chat ms / message s; pins ns (normalize in owui, not here).
