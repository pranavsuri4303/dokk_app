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

## TD-5 — Real-device iOS session path untested

- **What:** DEBUG-sim builds use FileSessionStore (container file) because
  the sim keychain rejects ad-hoc signatures (-34018) and fake-team
  entitlements make SpringBoard deny launch. Real-device iOS session path
  is untested until a dev-team signing identity exists. (Items 1–3 closed
  by lane 1.5c: model picker, parser dedup into EventParsers.swift, in-app
  PKCE login UI + @AppStorage server URL, DEBUG CLI seed removed.)
- **Trigger:** dev-team signing identity / first real-device build.
- **Owner:** swift-apple lane; integrator schedules.

## TD-7 — Polish-lane non-blockings (J6/J7, 2026-12-23)

- **What:** (1) @AppStorage("serverUrl") duplicated in four Swift files with
  identical defaults — single source of truth; (2) server URL change needs
  app restart (bridge constructed once in root init) — rebuild bridge on
  change or document; (3) loginPollTask polls 1 s until completion; add
  onDisappear/scenePhase cancellation so backgrounded mid-login tasks stop;
  (4) parseToolName bridge wrappers filter the literal "tool" default —
  named constant; (5) file_search_call/computer_call render raw type strings
  instead of vendor display names (cosmetic, pre-existing).
- **Trigger:** next apple refactor lane.
- **Owner:** swift-apple lane.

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

## TD-8 — OWUI-reference removal (Dokk-native naming) — rename DONE 2026-12-30

- **What:** operator directive 2026-12-24: product/code naming goes
  Dokk-native. New components use `dokk-server`, `dokk-web`, `dokk-macos`,
  `dokk-ios`, `dokk-android`, `dokk-linux`, `dokk-windows` (+ arch variants
  arm64/x86_64) from the first commit. Existing OWUI-flavored identifiers
  (OWUI-named crate, `Owui*` types, app bundle names) rename in
  behavior-preserving refactor lanes. Vendor `x-source` citations and
  OWUI-shaped wire paths stay — provenance and contract, not branding.
- **DONE 2026-12-30 (rename lane):** `crates/dokk-owui` → `crates/dokk-client`
  (crate `dokk-client`, module `dokk_client`); `OwuiClient` → `DokkClient`,
  `OwuiError` → `DokkClientError` (UniFFI `DokkError` unchanged; wire errors map
  onto it), `OwuiModel*` / `OwuiAccessGrant` → `DokkClient*`, `OwuiState` →
  `ClientState`, `OwuiChatMessage` → `ClientChatMessage`. Skill
  `.agents/skills/dokk-owui-check` → `.agents/skills/dokk-wire-check`. Gates,
  baselines, crate cards, README/SPEC/`docs/architecture.md` branding, and the
  affected contract-slice `x-dokk-note` paths updated. Vendor citations,
  `docs/legal.md`, CHANGELOG history, and `docs/plans|process|spikes/**` keep
  their historical OWUI references.
- **Remaining (optional, separate lanes):** `dokk-domain` → `dokk-protocol`
  (neutral name; DSH `sdk-protocol` alignment); Apple target rename
  `DokkMac`/`DokkiOS` → `dokk-macos`/`dokk-ios` (bundle ids may stay);
  DSH-inspired vocabulary for new work (`workspace-files`, `workspace-changes`,
  `WorkspaceFilesPanel`, `DocumentPreview`, `CodeViewer`, `DokkWorkspaceFile*`).
  Details: `docs/plans/file-viewers-2026-12-30.md`.

## TD-10 — Apple native-UI correctness (remaining surfaces)

- **What:** Sidebar now uses `List(selection:).listStyle(.sidebar)` +
  `.searchable` + `NavigationSplitView`. Remaining: atomize composer,
  sign-in, and detail; keep tokens via `.tint` / appearance, never
  overriding native material.
- **Trigger:** next apple UI lane.
- **Owner:** swift-apple lane / integrator.

## TD-11 — Snapshot CI

- **What:** Swift Testing, naming, and `.xctestplan`s landed; macOS/iOS unit
  tests are local-only (`swift test`). macOS/Swift CI jobs (`macos-unit` /
  `ios-unit`) were removed in the self-hosted Linux CI cutover; snapshot CI
  stays deferred (references are environment-specific).
- **Trigger:** CI-generated references or deterministic rendering.
- **Owner:** swift-apple lane.

## TD-13 — Gallery visual gate

- **What:** Web `/gallery` and Apple DEBUG `GalleryView` (`--gallery`)
  landed. Remaining: web snapshot capture, and CI snapshots once TD-11
  can run on runners.
- **Trigger:** with TD-11 snapshot CI.
- **Owner:** design-system + swift-apple + web lanes.
