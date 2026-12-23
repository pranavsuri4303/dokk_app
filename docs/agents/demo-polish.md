# Lane 1.5c pack — demo polish (demo-polish)

TD-5 closure so the apps are self-sufficient: in-app PKCE login, model
picker, parser dedup, DEBUG CLI seed REMOVED. Tier T2 (swift-apple).
Runs on merged Phase 1 (main ≥ 2644fca); no Rust changes.

## Mission

1. **Login UI over the existing FFI surface** (crates/dokk-core/src/ffi/auths.rs):
   `login()` sync kick-off → `loginPrompt() async throws -> DokkLoginPrompt
   {approveUrl, state}` → open `approveUrl` in the system browser
   (NSWorkspace.shared.open / UIApplication.shared.open) → poll/await
   `loginState()` (NotStarted/Pending/Approved/Failed) → on Approved reload
   chats/models. `logout()` exists for a sign-out affordance. Surface these
   as methods on `DokkCoreBridge` itself (NOT the frozen DokkBridgeProtocol);
   ChatListModel gains the session/login state machine (init may take the
   core bridge; roots updated accordingly).
2. **Sign-in state replaces the DEBUG seed**: delete `seedFromCLISession`
   and `cliSession()` from DokkCoreBridge entirely. No session → distinct
   sign-in view (P4: not the empty-chats state); expired/revoked session
   (fetch errors / loginState Failed) → re-login affordance, never a silent
   empty list. Server URL: editable field in the sign-in view persisted via
   @AppStorage, default rocket-server; roots read it instead of hardcoding.
   Keep the store seam switch (KeychainSessionStore vs DEBUG-sim
   FileSessionStore) exactly as is.
3. **Model picker**: ChatStreamView.swift:317 hardcodes `qwen3.8-max` —
   bind a Picker (toolbar or composer) to ChatListModel.activeModelId over
   fetchModels(); fallback to the current default when the list is empty.
4. **Parser dedup**: parseToolName/parseCitation exist twice (DokkCoreBridge
   + ChatStreamModel) — one shared implementation (e.g. DokkShared or a
   Bridge-internal helper both call), identical vendor-nesting semantics
   (source.name / source.url / metadata[0].source; tool item name shapes).
   Keep/extend the existing tests as the dedup regression net.

## Owned files (R1 + lane-declared)

- `apple/Shared/Features/Chat/**`, `apple/Shared/ChatListModel.swift`,
  `apple/Shared/Views/**` (ChatListView + new sign-in/settings views).
- `apple/Bridge/DokkCoreBridge.swift` (login surface, seed removal, dedup).
- `apple/Shared/EventParsers.swift` (NEW — the deduped shared parser;
  integrator-approved lane-declared addition 2026-12-23).
- `apple/Tests/DokkSharedTests/**` (login state machine + picker + dedup
  tests with scripted fakes; copy existing cancellation/stale-load patterns).
- `apple/macOS/*.swift`, `apple/ios/*.swift` (roots: AppStorage server URL,
  pass core bridge into the model).
- `docs/agents/demo-polish.md` (findings).

## Frozen → escalate (R2)

`Package.swift` (new files live in existing target paths),
`apple/Shared/DokkBridge.swift` (protocol — bridge-own methods avoid it),
`DokkTheme.swift` / `design/tokens.json` (missing token → integrator),
all Rust (this lane touches none), `scripts/**`.

## Read first

- `docs/agents/_invariants.md`, `apple/AGENTS.md`, `docs/agents/chat-ui.md`
  (the surface you extend), `docs/agents/ffi-streaming.md` §login.
- Bindings: grep `loginPrompt|loginState|awaitLogin|logout|DokkLoginState`
  in apple/Bindings/DokkCore.swift (run `scripts/gate.sh make ffi` first —
  Bindings/Binaries are gitignored in fresh worktrees).
- Exemplars: ChatStreamModelTests (scripted StreamSource), ChatListModel
  stale-load guards, KeychainSessionStore/FileSessionStore seam.

## Gates

`make check`, `swift build && swift test` (apple/), `make swift-lint`,
ownership gate with the lane allowlist, `DOKK_APP_CONFIG=debug make app` +
`make ios-sim` must build. J7 judges the P4 bar for sign-in/picker states.

## Traps

- Login callbacks/state reads off-main: hop to @MainActor before touching
  model state; never block the main actor on awaitLogin.
- approveUrl opens the SYSTEM browser; the loopback callback lands in the
  Rust flow — the UI only observes loginState, never parses tokens (R9).
- Sim keychain stays broken for ad-hoc (TD-5 note): FileSessionStore switch
  must survive; do not "fix" it with entitlements (SpringBoard denies launch).
- Removing the seed means first launch shows sign-in — that is the goal;
  do not re-add any CLI-credential reading.
- Timestamps unit-explicit from FFI; no magnitude guesses.
- `loginState()` is FLOW-only (NotStarted between launches): auth state must
  restore from `currentSession()` at model INIT (the root gates ChatListView
  — and its load() — behind signedIn), else every relaunch demands re-login
  (post-APPROVE miss, fixed 2026-12-23, testStoredSessionRestoresSignedInOnLoad).
- The PKCE flow task flips login_phase itself (fix 2026-12-23): polling
  loginState() is a complete consumer; await_login() only reports. Before
  that fix, polling-only UIs hung on Signing in after a good callback.
