# Tech debt register

Tracked debt with an owner and a trigger — not a backlog of guesses. Items
land here instead of inflating code comments or review prose (user directive
2026-12-23). Close entries by deleting them with the fixing commit.

## TD-1 — Comment bloat reduction pass

- **What:** verbose doc comments and essay-style module headers across
  `crates/**` and `apple/**` (restated signatures, narrated obvious logic,
  multi-paragraph preambles). Target: why-over-what, lean density.
- **Why deferred:** a repo-wide comment rewrite mid-port would churn every
  lane diff and conflict with running work. New code is lean from now
  (`_invariants.md` style rule); the existing-code pass runs at the next
  stable architecture point.
- **Trigger:** Phase 1 wedge merged + architecture stable.
- **Owner:** integrator schedules a dedicated `refactor/comment-density`
  lane per crate; deterministic gate first (TD-2 comment-density metric).

## TD-2 — Deterministic review gates

- **What:** move remaining LLM-review checks into scripts (P7):
  1. `x-source` citation validator — every contract citation resolves to a
     real vendor file:line containing the claimed evidence.
  2. Wire-test coverage check — every contracted endpoint has a
     MockTransport test (parse contract paths vs test names).
  3. Comment-density metric — comment/code ratio per file, threshold gate
     (feeds TD-1).
  4. Frozen-file touch detector — lane diff paths vs R1 ownership globs.
- **Why deferred:** built after the wedge so gates encode the settled
  patterns, not moving ones.
- **Trigger:** next stable architecture point; before Wave 2a swarm.
- **Owner:** integrator; `lane-review.md` shrinks to judgment-only once
  these land.

## TD-3 — Cross-platform minimum-working demo

- **What:** at the stable point, demonstrate something working on every
  existing platform: macOS .app live streaming, iOS sim same, CLI live
  round-trip — with run instructions shown to the user (plan §8 + user
  directive 2026-12-23). Windows/Linux/Android follow the native-everywhere
  scope later.
- **Trigger:** Phase 1 merge train complete (1.4 + 1.5b landed).
- **Owner:** integrator demo pass, not a code lane.

## TD-4 — REST SSE delta visibility (live finding 2026-12-23)

- **What:** `dokk ask` new-chat path: server persisted the exact reply
  (`chats show` → `assistant: DOKK-LIVE-OK`) but the CLI printed no text
  deltas ("tool-only or empty response"). Either REST chunks carry a shape
  `delta_text()` doesn't read, or the server routes deltas elsewhere on the
  new-chat path. Relates to completions.json x-needs-human item 2 (REST vs
  socket duplication, unverified).
- **Trigger:** Lane 1.1 realtime merged — verify socket path first (primary),
  then REST fallback with live capture; fix in the owning layer.
- **Owner:** realtime/completions lane + Lane 1.6 live evidence.