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

## TD-8 — OWUI-reference removal (Dokk-native naming)

- **What:** operator directive 2026-12-24: product/code naming goes
  Dokk-native. New components use `dokk-server`, `dokk-web`, `dokk-macos`,
  `dokk-ios`, `dokk-android`, `dokk-linux`, `dokk-windows` (+ arch variants
  arm64/x86_64) from the first commit. Existing OWUI-flavored identifiers
  (`dokk-owui` crate, `OwuiClient`/`OwuiError`, app bundle names) rename in
  behavior-preserving refactor lanes. Vendor `x-source` citations and
  OWUI-shaped wire paths stay — provenance and contract, not branding.
- **Why deferred:** crate/type renames touch frozen files (Cargo*, lib.rs,
  UniFFI namespace, Swift imports) — integrator-only with user OK; churn
  mid-server-build would conflict with running lanes.
- **Trigger:** server scaffolding settled (new names land there first);
  rename lanes scheduled after, one crate/bundle at a time.
- **Owner:** integrator; `refactor/dokk-native-naming` lanes.

## TD-9 — Cross-platform design system + guardrails (spike first)

- **What:** operator directive 2026-12-24: web/macOS/iOS (later Android/
  Linux/Windows) share one design system — color, type, spacing, radii,
  elevation, motion — generated from `design/tokens.json`. Explicit UX
  direction: denser than OWUI (operator dislikes its whitespace-heavy
  layout and missing empty placeholders), purposeful empty states,
  feature-rich surfaces. Spike defines token schema (primitive → semantic
  → component), per-platform generators, component anatomy specs, and
  deterministic guardrails (tokens-only greps per platform, drift checks,
  contrast/a11y, density + empty-state checklist in P4). Shared values,
  not shared widgets — native rendering per platform for fast native feel.
- **Trigger:** spike verdicts approved BEFORE web app (scope step 5) and
  the next apple UI lane; generators/gates land with the web lane.
- **Owner:** design-system agent + integrator; spike output
  `docs/spikes/design-system-2026-12-24.md`.

## TD-10 — Apple native-UI correctness (sidebar first)

- **What:** D3 sidebar reimplemented native macOS sidebar chrome by hand and
  fought `NavigationSplitView`: custom `ScrollView`/`LazyVStack` (no
  `List(.sidebar)` material/selection), flat `.background` overriding sidebar
  vibrancy, manual `.frame(width:)`+`.animation` racing `columnVisibility`,
  `matchedGeometryEffect` on conditionally-inserted views (janky collapse),
  manual selection/hover rects, custom search box + in-sidebar toggle.
  **Fix (native APIs):** `List(selection:).listStyle(.sidebar)` +
  `.searchable(placement:.sidebar)` + `NavigationSplitView(columnVisibility:)`
  + toolbar sidebar toggle + `.safeAreaInset(edge:.bottom)` footer; tokens via
  `.tint`/`.preferredColorScheme(.dark)`, never overriding native material.
  Sidebar lands first; then atomize composer/sign-in/detail + retire
  `DokkSidebarItem` manual selection.
- **Trigger:** now (sidebar); remaining surfaces next apple UI lane.
- **Owner:** swift-apple lane / integrator.

## TD-11 — Swift Testing + snapshot testing + naming + test plans + CI

- **What:** operator directive 2026-12-25: proper Apple testing. (1) Migrate
  XCTest → **Swift Testing** (`import Testing`, `@Test`, `#expect`, traits,
  parameterized tests). (2) **Snapshot testing** for native SwiftUI views
  (Point-Free `swift-snapshot-testing`, `.image` strategy) — render
  sidebar/shell/components to reference PNGs; deterministic gate for the
  "looks ugly/wrong" regression class (TD-10). (3) Test **naming convention**
  (suite = type/feature, test = `behavior_underCondition_expectation`),
  reflected in CI job/test identifiers. (4) **`.xctestplan` test plans**
  (unit + snapshot + UI, per platform). (5) Named CI test jobs
  (`macos-unit`, `macos-snapshot`, `ios-unit`) with clear test reporting.
- **Trigger:** after TD-10 sidebar fix; apple infra lane.
- **Owner:** swift-apple lane.
- **Deferred (2026-12-25):** the `macos-snapshot` CI job is removed — SwiftUI
  offscreen snapshot references are environment-specific (rendered on macOS 26.5,
  diverge on macos-latest runners). Snapshot tests remain a local-only gate.
  Re-enable once references are CI-generated or rendering is deterministic.

## TD-12 — Xcode projects for Mac + iOS (openable in Xcode)

- **What:** apps are SwiftPM-only (no `.xcodeproj`) — cannot open/run/debug
  in Xcode with schemes, signing, simulators, test plans. Generate proper
  Xcode projects via **XcodeGen** (`project.yml` → `DokkMac.xcodeproj` +
  `DokkiOS.xcodeproj`, shared workspace) with app targets, schemes, signing
  config, run destinations, and the TD-11 test plans. SwiftPM stays the CI
  build core (`swift build`); Xcode projects are the IDE/dev surface.
- **Trigger:** apple infra lane (with TD-11).
- **Owner:** swift-apple lane.

## TD-13 — Component gallery (all apps, all states, snapshot-backed)

- **What:** operator directive 2026-12-25: a **very thin** hidden showcase of
  every design-system component in all variants/states (button
  primary/secondary/ghost/destructive × default/hover/pressed/loading/disabled;
  input default/focus/error/disabled; badge/avatar/card/sidebar-item/chat-bubble/
  empty-state/spinner/divider). A living style guide + visual contract.
  **All user-facing apps:** Swift `GalleryView` (DEBUG-only, hidden entry) and
  Svelte web `/_gallery` route — a thin wrapper enumerating the component
  library, no business logic. **Snapshot-backed** (TD-11): snapshot tests
  capture the gallery per platform → deterministic visual-regression gate +
  reference images double as the gallery's source of truth.
- **Trigger:** with TD-11 snapshot testing; gallery wrapper lands per app.
- **Owner:** design-system + swift-apple + web lanes.