# Spike: Swift UI stack — buy vs build

Date: 2026-12-23. Method: web research + shallow clones in `/tmp/spike-swift/<name>`
(repo read-only). Local toolchain: Swift 6.3.3 / Xcode 26.6. Repo context: `apple/Package.swift`
is swift-tools 5.9 (macOS 14 / iOS 17), targets `DokkShared` + `DokkMacOS` + `DokkiOS`;
UI backlog is `docs/plans/full-client-port.md` §5.4; `crates/dokk-local` already has a sandboxed
`portable-pty` session and a 354-line Ollama client; `dokk-owui` must stay WASM-ready.

License note: every candidate is MIT (SwiftTerm, MarkdownUI, Splash, KeyboardShortcuts, GRDB,
ollama-rs, Textual, HighlightSwift; HighlightSwift bundles BSD highlight.js). No license blockers.

## 1. SwiftTerm — ADOPT (pin v1.99.6)

| Fact | Value |
|---|---|
| Repo / license | migueldeicaza/SwiftTerm · MIT |
| Health | latest tag **v1.99.6** (2026-12-08); HEAD 2026-12-17; pushed 2026-12-18; 1.8k stars; 102 open issues |
| Platforms | iOS 14+ / macOS 11+ (fits macOS 14 / iOS 17); 156 Swift files; SwiftPM tools **6.2**, Swift 6 mode |
| Maturity | xterm.js lineage; used by Secure Shellfish, La Terminal, CodeEdit; Ghostty-derived tests, fuzzed; Sixel/Kitty graphics, Metal optional |

**Integration shape.** Exposes `TerminalView` (NSView on macOS, UIScrollView on iOS) + a
`@MainActor` `TerminalViewDelegate`: outgoing input via `send(source:data:)`, resize via
`sizeChanged`, feed output with `feed(byteArray:)` / `feed(text:)`. The built-in
`LocalProcessTerminalView` spawns its own process — **do not use it**; we drive bytes from
`crates/dokk-local/src/pty.rs`. The repo ships only an internal DEBUG `UIViewRepresentable`
example; there is no public SwiftUI wrapper, so we write thin `NSViewRepresentable` /
`UIViewRepresentable` adapters ourselves (small, well-trodden pattern).

**Seam.** `apple/Shared/Features/Terminal/` (SwiftUI terminal screen + session view model) with
platform representables in `apple/macOS` and `apple/iOS`. Data seam: new flat UniFFI stream/commands
in `dokk-core` (`cfg(target_os = "macos")`) over `dokk-local::pty` (`PtySession` read/write/resize/kill).
On iOS no local process can be spawned — reuse the same view read-only for server `open-terminal`
event rendering.

**Cost.** Moderate: 1–2 days wrapper/input/resize/selection/theme; 1–2 days PTY FFI stream.
**Risks.** 2.0 API transition: README/main document the 2.0 API (breaking vs 1.x); v1.99.x are the
transition tags, so pin `v1.99.6` and plan for a 2.0 bump. Package manifest requires Swift 6.2
(fine locally, check CI when Apple builds are added) and pulls a build-tool plugin plus
swift-png/swift-argument-parser/docc packages. 102 open issues is normal for an emulator surface.

## 2. MarkdownUI — ADOPT now behind a seam (maintenance mode); Textual = watch

| Fact | Value |
|---|---|
| Repo / license | gonzalezreal/swift-markdown-ui · MIT |
| Health | last release **2.4.1** (2025-10-13); last push 2025-12-28; 3.9k stars; 63 issues; **maintenance mode** announced 2025-12-28 |
| Platforms | macOS 12+ / iOS 15+; 126 Swift files; cmark-gfm parser; transitive NetworkImage, swift-snapshot-testing (tests only) |
| Streaming | no incremental API: each content change reparses the whole document (`cmark_parser_new` → `feed` → `finish`); `MarkdownContent` can pre-parse |

**Streaming verdict.** Usable for token streaming if deltas are throttled/coalesced in the view
model (e.g. ~10–15 Hz) and the growing message is one `Markdown` view; parsing is C-speed cmark and
SwiftUI diffing handles the prefix. Keep last frames' code blocks as plain monospace until the fence
closes to avoid layout churn. Textual (same author, MIT, `0.5.0` 2026-06-15, 939 stars, pre-1.0) is
the successor but still 0.x and has an open bug (#47) for UI slowdown on streamed re-parses;
switching now trades a stable lib for an alpha. Hide the choice behind our own view so a later swap
is one file.

**Code block styling.** MarkdownUI exposes `Theme.codeBlock` (`BlockStyle<CodeBlockConfiguration>`),
so syntax highlighting drops in cleanly; map all styles to `DokkTheme` tokens (P4).

**Seam.** `apple/Shared/Features/Chat/MessageMarkdownView.swift` (replaces `Text` in
`apple/Shared/Views/MessageBubbleView.swift`), `apple/Shared/Theme/MarkdownTheme.swift` for
token-derived theme; add SPM dep to the `DokkShared` target in `apple/Package.swift`.
**Cost.** Low: ~0.5–1 day + theme mapping. **Risks.** maintenance mode (security/bug fixes only),
full-doc reparse on long streamed messages, extra NetworkImage dependency, tables need iOS 16+/macOS 13+ (fine).

## 3. Splash — REJECT (Swift-only, stale); consider HighlightSwift or build minimal

| Fact | Value |
|---|---|
| Repo / license | JohnSundell/Splash · MIT |
| Health | last release **0.16.0** (2022-06-14); last push 2024-05-27; 1.9k stars; 10 issues |
| Capability | ships **only `SwiftGrammar`**; `Grammar` protocol is extensible but no bundled grammars for Rust/Python/JSON; has `AttributedStringOutputFormat`; Foundation-only, no AppKit dependency |

**Verdict.** Reject as the multi-language highlighter for a developer chat workspace: stale (four
years since release) and one language out of the box. If only Swift snippets matter, vendor the 35
files (MIT) or port the tiny grammar; otherwise evaluate **HighlightSwift** (MIT, highlight.js/BSD
via JavaScriptCore, 50+ languages, AttributedString + SwiftUI `CodeText`, iOS 15+/macOS 13+) or ship
v1 code blocks as monospace + copy button with a small custom tokenizer later. "Port-subset" only
if we insist on first-party highlighting with zero JS engine.

**Seam (if adopted/vendored).** A `CodeBlockStyle` inside
`apple/Shared/Features/Chat/MessageMarkdownView.swift`; no Rust/core involvement.

## 4. KeyboardShortcuts — ADOPT for macOS global hotkeys (not a command palette)

| Fact | Value |
|---|---|
| Repo / license | sindresorhus/KeyboardShortcuts · MIT |
| Health | **3.1.0** (2026-09-11); pushed 2026-09-11; 2.75k stars; 3 open issues; 11 Swift files |
| Platforms | **macOS 10.15+ only** (`Package.swift`); tools 6.2, `defaultIsolation(MainActor.self)`; Carbon `RegisterEventHotKey`, sandbox/MAS-safe, UserDefaults-backed `Recorder`, dynamic `Name`s |

**Command palette fit.** None — it only registers/listens for user-customizable global hotkeys
(`onKeyDown`/`onKeyUp`, `KeyboardShortcuts.Recorder` UI). The palette itself is ours:
`apple/Shared/Features/CommandPalette/` built on SwiftUI `Commands`/`CommandMenu`,
`.keyboardShortcut`, `@FocusedValue`, `onKeyPress` and a command registry. KeyboardShortcuts handles
the macOS "quick-ask from anywhere / menu-bar item" global hotkey piece (§5.4).
**iOS story.** No global shortcuts on iOS (OS has no such API); use in-app hardware-keyboard
shortcuts via SwiftUI `keyboardShortcut` on iPadOS/iOS 17. Package must not enter the iOS graph —
attach the dependency to the `DokkMacOS` target only (or a new macOS-only SwiftPM target), not
`DokkShared`.
**Seam.** `apple/macOS/Features/Shortcuts/GlobalShortcuts.swift` + settings recorder view; the
shared palette lives in `apple/Shared/Features/CommandPalette/`.
**Cost.** Low: ~0.5–1 day integration; palette build itself is a separate 2–4 day UI feature.
**Risks.** platform isolation (macOS-only dependency), Carbon legacy but battle-tested, tools 6.2
toolchain requirement, shortcut conflicts only warned (not prevented).

## 5. GRDB — ADOPT in the Swift layer; tantivy = REJECT for v1

| Fact | Value |
|---|---|
| Repo / license | groue/GRDB.swift · MIT |
| Health | **7.12.1** (2026-11-30); pushed 2026-12-11; 8.8k stars; 15 issues |
| Platforms | iOS 13+ / macOS 10.15+; Swift 6.1+ / Xcode 16.3+; tools 6.1; bundles/uses SQLite with **FTS5 enabled by default since 6.7**; WAL, migrations, `ValueObservation` |

**Layer ownership.** Local cache + outbox + chat FTS is *client-local presentation/sync state*
(§5.4 explicitly allows it; not server-state rebuilding). It belongs in Swift, not Rust:

- `dokk-owui` must remain pure OWUI + WASM-ready; SQLite (rusqlite) or tantivy in the core would
  pollute that graph and break WASM. WASM-readiness is only promised for `dokk-owui`, but a
  Rust-owned DB would also force every list/search refresh across UniFFI and lose native
  `ValueObservation` reactivity in SwiftUI lists.
- GRDB gives SwiftUI-direct observation, transactions for the outbox, schema migrations, and FTS5
  (`FTS5Pattern`, `bm25()` ranking, snippets, prefix/phrase queries) — all we need for chat-scale
  corpora (thousands–tens of thousands of messages).
- Tantivy is a heavyweight Rust dependency with on-disk segment index directories, long compile
  times, and its own schema/format churn; its advantages (tunable BM25, custom/CJK tokenizers,
  million-document scale) are not needed for a personal chat history. Revisit only if the corpus or
  CJK search requirements grow.

**Seam.** New Swift storage module `apple/Shared/Storage/` (or `Features/Storage/`):
`AppDatabase.swift` (GRDB queues/migrations), `ChatCacheStore`, `OutboxStore`,
`ChatSearchIndex` (FTS5 virtual table + triggers/sync), exposed behind a `LocalStore` protocol so
view models and the cache/outbox lane consume it; no FFI changes. CLI stays stateless/direct.
**Cost.** Low–medium: ~1–2 days schema/migrations + 2–3 days outbox/sync logic + ~1 day FTS.
**Risks.** Swift 6.1+ requirement; schema migration discipline; keep cache derived from server DAG
(state never authoritative); CI Apple build gate should use a current Xcode.

## 6. ollama-rs — BUILD (keep hand-rolled); defer adoption

| Fact | Value |
|---|---|
| Repo / license | pepperoni21/ollama-rs · MIT |
| Health | **v0.3.7** (2026-11-28); HEAD 2026-12-22 (NDJSON framing fix); 1.06k stars; 8 issues; 34 Rust src files |
| API | `send_chat_messages_stream` (NDJSON via async-stream/tokio-stream), `list_local_models`, chat options/tools/think/logprobs, embeddings, model management. `reqwest` 0.13, `rustls` feature available; **default features enable `reqwest/default-tls`** — must set `default-features = false, features = ["rustls", "stream"]`. Non-optional deps: schemars, url, log, async-stream, static_assertions, thiserror. No `/api/version` availability helper found |

**vs our client** (`crates/dokk-local/src/ollama.rs`, 354 lines incl. tests): we cover exactly the
v1 fallback surface — `available()` (`/api/version`, short timeout, never errors), `list_models()`
(`/api/tags`), `chat_stream()` (`/api/chat`, manual NDJSON line-buffering state machine with a pure
unit-testable parser). It respects the SPEC dependency table (reqwest rustls only), has pedantic
clippy/fmt coverage, and needs no error/type conversion layer. ollama-rs would mostly add code we
don't need today and force mapping its error/stream types into `LocalError`/FFI records anyway.
**Verdict.** Keep hand-rolled for v1 (build). Adopt later only if we take on embeddings, tool-call
streaming, `think`/`options` knobs or model pull/create/show — then swap behind the same
`OllamaClient` seam (half-day migration).
**Seam.** `crates/dokk-local/src/ollama.rs` + `crates/dokk-local/Cargo.toml` (only if adopted).

## Summary

| Component | Verdict | Primary seam | Cost |
|---|---|---|---|
| SwiftTerm | **Adopt** (pin v1.99.6) | `apple/Shared/Features/Terminal/` + macOS/iOS representables ← `dokk-core` PTY FFI ← `dokk-local::pty` | Moderate |
| MarkdownUI | **Adopt** behind seam, throttled streaming | `apple/Shared/Features/Chat/MessageMarkdownView.swift` + theme | Low |
| Splash | **Reject** (stale, Swift-only); HighlightSwift or minimal custom | MarkdownUI `codeBlock` style | Low |
| KeyboardShortcuts | **Adopt** macOS-only; palette is build | `apple/macOS/Features/Shortcuts/`; `apple/Shared/Features/CommandPalette/` | Low (+palette) |
| GRDB | **Adopt** in Swift; **tantivy reject** | `apple/Shared/Storage/` (`LocalStore` protocol) | Low–medium |
| ollama-rs | **Build** (keep hand-rolled); defer | `crates/dokk-local/src/ollama.rs` | None now |

## Top risks

1. **Swift toolchain floor.** SwiftTerm (tools 6.2), KeyboardShortcuts (tools 6.2), GRDB (Swift 6.1 /
   tools 6.1) exceed the repo's 5.9 manifest and the `macos-14` CI runner's likely default Xcode.
   Local Xcode 26.6 is fine, but any Apple build CI must use Xcode 16.3+/26.x. Verify before merges.
2. **MarkdownUI maintenance mode + full-doc reparse.** No incremental parser; Textual is 0.x with an
   open streaming-lag issue. Mitigate with an owned `MessageMarkdownView` seam + delta throttling.
3. **SwiftTerm 2.0 API transition.** Pin `v1.99.6`; README/main describe 2.0 with breaking changes.
   Its Package.swift pulls a build-tool plugin and extra packages.
4. **Platform isolation in SPM.** KeyboardShortcuts is macOS-only; never link it into `DokkShared`/iOS.
   New per-platform Swift targets/dirs are needed in `apple/Package.swift`.
5. **Layer discipline.** GRDB/FTS must stay Swift-side client cache state; do not put SQLite/tantivy
   in `dokk-owui` or `dokk-core`. Cache must remain derived from the server DAG (never server state).
6. **Splash staleness / single language.** Only Swift grammar shipped; avoid locking code rendering to it.

## Recommended adoption order

1. **MarkdownUI** + throttle + theme seam (chat value now; swap Textual later if it matures).
2. **KeyboardShortcuts** (macOS quick-ask; pair with building the shared command palette).
3. **GRDB** when the offline cache/outbox lane starts, then FTS5 search on the same database.
4. **SwiftTerm** in Phase 3 alongside the `dokk-local` PTY → UniFFI stream work.
5. **ollama-rs**: do not adopt now; revisit when Ollama features beyond chat/tags are needed.

## Sources

- SwiftTerm: https://github.com/migueldeicaza/SwiftTerm (releases, Package.swift, README, LICENSE)
- MarkdownUI: https://github.com/gonzalezreal/swift-markdown-ui ; announcement https://github.com/gonzalezreal/swift-markdown-ui/discussions/437 ; Textual https://github.com/gonzalezreal/textual and issue #47
- Splash: https://github.com/JohnSundell/Splash ; HighlightSwift https://github.com/appstefan/HighlightSwift
- KeyboardShortcuts: https://github.com/sindresorhus/KeyboardShortcuts
- GRDB: https://github.com/groue/GRDB.swift (README, Documentation/FullTextSearch.md)
- ollama-rs: https://github.com/pepperoni21/ollama-rs (Cargo.toml, src, releases)
- Local baseline: `crates/dokk-local/src/{ollama,pty}.rs`, `crates/dokk-local/Cargo.toml`, `SPEC.md`, `docs/plans/full-client-port.md` §5.4
