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
  lane per crate. The ratchet gate LANDED (TD-2 closed): baseline 139 files,
  median ratio 0.405; worklist = `python3 scripts/check-comment-density.py
  --report 20`; after the pass, `--update-baseline` holds the gain.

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
- **Live evidence (Lane 1.6 `dokk verify` + integrator re-run with the
  realtime feature enabled):** REST SSE = **0 chunks in 30 s**, twice, while
  the server persists the reply — REST carries no deltas on the new-chat
  path. Socket = connected with the real sid, **events flowing** (1
  tool/status event inside the 30 s probe window; no text delta observed
  YET — the agentic loop runs tools before the answer phase, so the probe
  window likely ends too early).
- **Remaining:** sustained socket observation — the 1.5b streaming UI demo
  is the decisive capture (continuous listen, not a 30 s window). If deltas
  still don't arrive, inspect `chat:completion` envelope variants vs
  `decode_envelope` and the vendor emission sites (realtime.json cites).
- **Owner:** Lane 1.5b demo capture; fix in the owning layer (P6).

## TD-5 — Chat UI follow-ups (J7 non-blocking, 2026-12-23)

- **What:** (1) ChatStreamView.swift:317 hardcodes model id `qwen3.8-max`
  instead of consuming ChatListModel.activeModelId — model-selection UI is
  a later lane; (2) parseToolName/parseCitation duplicated between
  DokkCoreBridge.swift and ChatStreamModel.swift with minor signature
  differences — dedup into one shared parser; (3) app roots hardcode the
  rocket-server URL and DokkCoreBridge carries a DEBUG-only Keychain seed
  from the CLI session (TD-3 demo) — replace with in-app PKCE login UI
  (FFI login()/DokkLoginPrompt already exist) + a server settings surface.
- **Trigger:** model-picker/settings lane (Wave 2 UI) / next apple refactor.
- **Owner:** swift-apple lane; integrator schedules.