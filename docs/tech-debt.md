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

## TD-5 — Chat UI follow-ups (J7 non-blocking, 2026-12-23)

- **What:** (1) ChatStreamView.swift:317 hardcodes model id `qwen3.8-max`
  instead of consuming ChatListModel.activeModelId — model-selection UI is
  a later lane; (2) parseToolName/parseCitation duplicated between
  DokkCoreBridge.swift and ChatStreamModel.swift with minor signature
  differences — dedup into one shared parser; (3) app roots hardcode the
  rocket-server URL and DokkCoreBridge carries a DEBUG-only seed from the
  CLI session (TD-3 demo) — replace with in-app PKCE login UI (FFI
  login()/DokkLoginPrompt already exist) + a server settings surface;
  (4) DEBUG-sim builds use FileSessionStore (container file) because the
  sim keychain rejects ad-hoc signatures (-34018) and fake-team
  entitlements make SpringBoard deny launch — real-device iOS session
  path is untested until a dev-team signing identity exists.
- **Trigger:** model-picker/settings lane (Wave 2 UI) / next apple refactor.
- **Owner:** swift-apple lane; integrator schedules.

## TD-6 — CLI `ask` cannot show new-chat text (REST-only consumer)

- **What:** TD-4 live verdict (2026-12-23): on the vendor-native new-chat
  path text deltas route exclusively via socket.io; REST SSE carries zero
  chunks. `dokk ask` is REST-only, so new-chat replies print nothing even
  though the server persists them. Give `ask` a socket subscribe path when
  a PKCE session exists (reuse SocketIoRealtime + the verify probe's
  observation loop), keeping REST for API-key mode.
- **Trigger:** Wave 2 CLI lane (or integrator follow-up before the demo
  narrative claims `ask` streams).
- **Owner:** dokk-cli lane; contract evidence in completions.json
  x-dokk-note.resolution.