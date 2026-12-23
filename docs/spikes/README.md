# Spike verdicts — integrator decisions

Timeboxed research per plan §5.5. Full reports alongside; decisions below are
binding until a later spike supersedes them. Adoption = integrator dependency
PR between waves (R2), never a lane silently adding deps.

| Spike | Report | Decision (2026-12-23) |
|---|---|---|
| socket.io client | [socketio-client.md](socketio-client.md) | **ADOPT `socketio-next =0.2.1`** (MIT, `default-features=false, features=["rustls"]`, exact pin) behind the `Realtime` trait, native-only cfg. Live-verified vs python-socketio 5.16.2: websocket-only, CONNECT auth, acks, rotation via `auth_with`, reconnect, rustls+wss. Crate youth (0.2.x) mitigated by pin + trait seam (hand-roll fallback stays possible). Reject `tf-rust-socketio` (native-tls); `sioc` runner-up (no auth callback). **Lane 1.1 amended.** |
| Swift UI stack | [swift-ui-stack.md](swift-ui-stack.md) | **ADOPT**: SwiftTerm v1.99.6 (terminal UI, `Features/Terminal/`), MarkdownUI 2.4.1 (message rendering behind `MessageMarkdownView` seam; throttle deltas ~10–15 Hz — no incremental parser), KeyboardShortcuts 3.1.0 (**macOS target only**; palette itself built in `Features/CommandPalette/`), GRDB 7.12.1 (local cache/outbox/FTS5 in `apple/Shared/Storage/` — Swift layer, keeps dokk-owui WASM-clean). **REJECT**: Splash (stale; HighlightSwift is the fallback if highlighting becomes a need), tantivy (overkill), ollama-rs (keep hand-rolled client). Adoption order: MarkdownUI → KeyboardShortcuts → GRDB → SwiftTerm. |
| Apple packaging | [apple-packaging.md](apple-packaging.md) | **Layout + bundling VERIFIED end-to-end** (Swift 6.3.3): targets `DokkCoreFFI` (binaryTarget) / `DokkCore` (Bindings/) / `DokkShared` / `DokkBridge` / `DokkMac` / `DokkiOS`; bindgen via `uniffi_bindgen_swift()` + `--swift-sources --headers --modulemap` (current script's `generate --module-name` invalid in 0.33; omit `--xcframework`); `bundle-mac-app.sh` with resource bundles at **.app root** + ad-hoc codesign; iOS sim via `swift build --triple` + simctl. **Keychain stays in Swift** (ad-hoc cdhash pins Rust-side ACLs → per-rebuild prompts); dokk-core gets a `SessionStore` seam. Lanes 1.4/1.5 + Phase 0.4 amended. |
| skills / AGENTS.md | [skills-security.md](skills-security.md) | **Borrow 5 sources** for the Phase 0.7 worker kit: Trail of Bits `rust-review` (capability-gated unsafe/FFI/panic checklist — skip its worker pipeline), GitLab `rust-unsafe-ffi-review` (ANSSI SAFETY/FFI rules), Anthropic `claude-code-security-review` (diff-aware scan + false-positive filter, MIT), OWASP mobile code-review play (MASVS/MASTG auth/storage), twostraws Swift-Concurrency-Agent-Skill (Sendable/MainActor/actor rules). AGENTS.md skeleton (authority chain → read-first pointers → own/never-touch → seams/exemplars → gates → stop/escalate → security → report) adopted for per-crate files. Per-skill must-catch checks recorded for `/secret-scan`, `/auth-review`, `/ffi-safety`, `/dep-audit`, `/swift-concurrency` (§6.1). |
| determinism & workflow speed | [determinism-and-workflow-speed.md](determinism-and-workflow-speed.md) | **ADOPT + installed**: cargo-nextest (compact test output), shellcheck, actionlint; bundled swift-format activated (`.swift-format`, generated code excluded); jq standardized for contracts. **TD-2 closed**: citation validator (19 real defects found+fixed on first run), wire-coverage gate, comment-density ratchet, frozen-file detector, realtime grep-checks, contract-check split (lane-safe domains / main-only aggregate). **Restart idempotency**: `wave-journal.py` (git-common-dir verdicts keyed by head sha) + `scripts/workflows/{precut-research,wave-runner}.js` templates; J6/J7 judgment-only after a haiku-run gate bundle. REJECT: llvm-cov, cargo-deny, SwiftLint, pytest, typos/taplo/machete/hyperfine. DEFER: XCUITest, cross-OS toolchains. Plan alias map corrected (sonnet→deepseek-v4-pro; settings are truth). |

## Follow-ups queued (integrator-owned)

1. `chore/deps-socketio` PR before Phase 1: workspace MSRV 1.80 → 1.85,
   `socketio-next =0.2.1` pin in dokk-owui (native cfg/feature), `cargo update`
   superset lockfile.
2. Phase 0.7 CI: bump macOS runner/Xcode so Swift ≥ 6.2 (SwiftTerm,
   KeyboardShortcuts) and ≥ 6.1 (GRDB) compile; local toolchain is 6.3.3.
   `swift-tools-version` raise decided with Lane 1.5 packaging.
3. Phase 2/3 dependency PRs adopt the Swift stack in the order above, each
   through `/dep-audit` (plan §6.1).
