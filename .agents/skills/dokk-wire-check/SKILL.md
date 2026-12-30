---
name: dokk-wire-check
description: Audit crates/dokk-client (and callers) against the five mandatory wire-compat contract rules (Open WebUI v0.14.3 floor) in docs/agents/_playbook.md; emit a pass/fail table with file:line evidence. Read-only.
---

# Wire-compat contract check

Audit the Dokk client SDK (`dokk-client`) against the five contract rules in
`docs/agents/_playbook.md`. Read-only: do not edit code. Scope: `crates/dokk-client/`,
`crates/dokk-core/`, `crates/dokk-cli/`, checked against `docs/api/domains/*.json`
(query with jq — never Read the aggregate whole).

**Scripts decide first (P7):** run `python3 scripts/check-realtime.py` (rule 2/3
realtime greps: browser markers, API-key-on-socket, auth payloads, sid
fabrication, sequence machinery), `python3 scripts/check-citations.py` (rule 4
citations), `python3 scripts/check-wire-coverage.py` (R4 tests). Cite their
output; LLM probes below are ONLY for judgment the scripts cannot encode.

1. **Chat DAG tree.**
   - `grep -rn "current_id\|currentId" crates/dokk-client/src` — serde-facing code must use
     camelCase `currentId`; a snake_case `current_id` in deserialization is a FAIL.
   - Read the flattener in `chats.rs` and its tests: must walk `currentId → root` and
     cover branching, mid-branch `currentId`, orphans. Judge edge-case intent.
   - Timestamps: message = Unix SECONDS, chat = MILLISECONDS. Judge conversion
     sites (FFI boundary) for unit intent, not just spelling.
2. **Auth split.** check-realtime.py covers the socket path. Judge the REST
   path: `sk-` keys never reach socket.io construction sites; session refresh
   single-flight intent in `auth.rs`.
3. **Server-side agentic loop.** check-realtime.py covers the quad mechanics.
   Judge callers (`dokk-cli`, `dokk-core`): no client-side tool/RAG/agent
   orchestration anywhere; new-chat path uses `parent_id:null` with `chat_id`
   omitted (vendor `main.py:1238+`).
4. **Contract fidelity.** citations gate covers x-source resolution. Judge:
   every wire field name read/written in `dokk-client` exists in its domain
   slice; undocumented field usage without a contract update is a FAIL.
   `grep -rn "openapi.json" crates/` — any runtime fetch is a FAIL (prod-disabled).
5. **Subagents as Workspace Models.**
   `grep -rni "subagent\|agent" crates/dokk-client/src crates/dokk-cli/src` —
   subagents selected by model id only; a Dokk-side agent loop/registry is a FAIL.

Also flag: `unsafe` outside deny policy and secrets in fixtures/logs
(`scripts/secret-scan.sh` covers tracked files; judge fixture scrub intent).

Output a table:

```
| Rule | Verdict | Evidence |
|------|---------|----------|
| 1 DAG tree | PASS/FAIL | path/file.rs:line — one-line reason |
...
```

Follow with numbered findings for every FAIL, each citing `file:line` and the minimal
fix. State explicitly which probes could not run and why.
