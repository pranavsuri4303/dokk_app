---
description: Audit crates/dokk-owui (and callers) against the five mandatory Open WebUI v0.14.3 contract rules in CLAUDE.md; emit a pass/fail table with file:line evidence. Read-only.
---

Audit the Open WebUI client against the five contract rules in CLAUDE.md. Read-only:
do not edit code. Scope: `crates/dokk-owui/`, `crates/dokk-core/`, `crates/dokk-cli/`,
checked against `docs/api/openapi-subset.json`.

For each rule, grep and read the evidence. Suggested probes (adapt as needed):

1. **Chat DAG tree.**
   - `grep -rn "current_id\|currentId" crates/dokk-owui/src` — serde-facing code must use
     camelCase `currentId`; a snake_case `current_id` in deserialization is a FAIL.
   - `grep -rn "parent_id\|parentId\|childrenIds\|children_ids" crates/dokk-owui/src` —
     confirm messages are modeled as a UUID-keyed map, not an ordered Vec from the wire.
   - Read the flattener in `chats.rs` and its tests: must walk `currentId → root` and
     cover branching, mid-branch `currentId`, orphans.
   - `grep -rn "timestamp" crates/dokk-owui/src` — message = Unix SECONDS, chat =
     MILLISECONDS. Any single-unit assumption for both, or ms→s confusion, is a FAIL.
2. **Auth split.**
   - `grep -rn "sk-\|api_key\|Bearer" crates/dokk-owui/src realtime.rs auth.rs` — an
     API-key header must never reach the socket.io transport; realtime must use the
     PKCE session with 15m refresh (`grep -rn "socket\|polling\|events:chat" crates/dokk-owui/src`).
3. **Server-side agentic loop.**
   - Read the completions request builder: body MUST always include `chat_id`, `id`,
     `session_id`, `stream: true`. `grep -rn "chat_id\|session_id\|stream" crates/dokk-owui/src/completions.rs`.
     Also check callers (`dokk-cli`) cannot bypass these fields.
4. **Contract fidelity.**
   - `grep -rn "openapi.json" crates/` — any runtime fetch of `/openapi.json` is a FAIL
     (disabled in prod).
   - Cross-check every OWUI field name read/written in `dokk-owui` against
     `docs/api/openapi-subset.json`. Undocumented field usage without a contract update
     is a FAIL.
5. **Subagents as Workspace Models.**
   - `grep -rni "subagent\|agent" crates/dokk-owui/src crates/dokk-cli/src` — subagents
     must be selected by model id only; a Dokk-side agent loop/registry is a FAIL.

Also flag: `unsafe` outside deny policy, missing tests for flattening edge cases, and
secrets in fixtures/logs (`grep -rn "sk-[A-Za-z0-9]" crates/`).

Output a table:

```
| Rule | Verdict | Evidence |
|------|---------|----------|
| 1 DAG tree | PASS/FAIL | path/file.rs:line — one-line reason |
...
```

Follow with numbered findings for every FAIL, each citing `file:line` and the minimal
fix. State explicitly which probes could not run and why.
