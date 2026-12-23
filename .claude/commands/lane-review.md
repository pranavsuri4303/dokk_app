---
description: J7 lane review — five OWUI rules + R1–R9 + embedded security checklists; APPROVE or REQUEST_CHANGES
---

# /lane-review <lane-branch>

Review `git diff main..<lane-branch>`. Output APPROVE or REQUEST_CHANGES with
numbered findings citing file:line. Blocking: any contract-rule or R-invariant
violation, any secret. Be pragmatic — judge the diff, don't invent process.

**Five rules (CLAUDE.md):** DAG map + camelCase + unit-correct timestamps;
auth split (no API key on socket.io); completions quad + real-or-omitted
session_id, no client orchestration; contract citations resolve to vendor
file:line; subagents = model ids only.

**Invariants:** `docs/agents/_invariants.md` R1–R9 (ownership, frozen files,
contract-first, wire tests, flat FFI, stubs, wasm cfg, no orchestration, secrets).

**Security checklists (folded in lieu of separate skills — P7 minimal machinery):**
- *Secrets:* run `scripts/secret-scan.sh`; fixtures scrubbed (tokens, emails,
  names, chat content, titles, paths, avatars, URLs); no argv secrets; redacted Debug.
- *Auth:* loopback-only callback, state validated before success page, no
  browser-marker headers, single-flight refresh, refresh-token preservation,
  Keychain/0600 storage.
- *FFI:* flat types, no panics across boundary, callbacks off-lock and
  thread-safe, no block_on inside runtime, explicit cancellation.
- *Swift concurrency:* Sendable/@MainActor hops, stored tasks cancelled,
  `.task(id:)` for keyed work, empty≠error, no stale-state races.
- *Deps (if Cargo.toml changed — integrator-only anyway):* exact pin rationale,
  rustls-only, license, maintenance, wasm impact.

**UI lanes additionally:** P4 bar (states/cancel/keyboard/a11y/tokens-only).
Verdict on the rebase diff if conflicts were resolved — prior approval is void.