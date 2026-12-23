# Spike — determinism & workflow speed (2026-12-23)

Task: retro-phase1-rust next-step 1. Inputs: wedge workflow transcripts
(`wf_e817762f-a5b`, 14 agents, extracted with python — no whole-JSONL reads),
retro incidents 1–5, TD-2 register. All verdicts below are **landed** in the
same branch unless marked DEFER/REJECT. Token efficiency was a selection
criterion: tools must produce compact, machine-decidable output so agents read
verdicts, not logs.

## (a) Deterministic testing — tool verdicts

| Tool | Verdict | Why / evidence |
|---|---|---|
| **cargo-nextest** (brew, installed) | **ADOPT** | 254 tests in 0.50 s, 1 explicit env-gated skip; `--status-level fail --final-status-level slow` prints only failures + summary (token-lean vs cargo test's per-binary noise). Retries/JUnit available later. Doctests still run via `cargo test --doc` (nextest skips them; 4 doc blocks exist). `make test` uses nextest when present, falls back to cargo test; CI installs it (taiki-e/install-action). |
| **shellcheck** (brew, installed) | **ADOPT** | Immediately caught SC2337 in `build-xcframework.sh` — a pipefail/grep race, same class as retro incident 4 — plus SC2094 in release.sh. Both fixed at the root. `make shell-check`, in `make check`. |
| **actionlint** (brew, installed) | **ADOPT** | Caught a **script-injection risk** in ci.yml (`github.head_ref` interpolated inline) + the same grep race. Fixed: env-passed branch + here-string. `make ci-lint` (local; CI workflows don't lint themselves). |
| **swift-format** (bundled, Swift 6.3.0 — zero install) | **ADOPT** | Repo `.swift-format` (4-space, 110 cols); one-time format of 10 files (49+/39−); `scripts/swift-lint.sh` excludes generated code (DokkTheme.swift, Bindings/). `make swift-lint` in `make check` + CI swift job. Rejects the need for SwiftLint. |
| **jq** (already installed) | **ADOPT as standard** | Contract slices are queried, never Read whole (aggregate is 307 KB > Read's 256 KB cap — a wedge reviewer hit exactly that). Encoded in lane-review/owui-check skills. |
| cargo-llvm-cov | **REJECT (now)** | Instrumented rebuilds cost disk + time (ENOSPC incident history); wire coverage is parse-based, not execution-based. Revisit only if execution coverage becomes a requirement. |
| cargo-deny | **REJECT (now)** | Dep additions are rare integrator PRs judged via `/dep-audit`; an advisory-DB fetch pipeline is machinery without a matching failure rate (P7). Revisit at native-everywhere when dep count grows. |
| SwiftLint | **REJECT** | Bundled swift-format covers formatting + lint; one tool, zero install. |
| typos / taplo / cargo-machete / hyperfine | **REJECT** | No observed failure class justifies the machinery (P7 minimal). |
| XCUITest / xcodebuild UI tests | **DEFER** | SwiftPM-only layout, no Xcode project/scheme. iOS deterministic smoke = `make ios-sim` + simctl install/launch (exists). Revisit when UI automation is worth the project machinery. |
| pytest | **REJECT** | The realtime fixture test is an env-gated cargo integration test spawning pinned python (`requirements-dev.txt`); nextest shows the explicit skip. No second test framework. |
| Windows/Linux/Android cross-checks | **DEFER** | No toolchains installed; the cross-platform contract today is the pure-Rust core + `cargo check --target wasm32` (CI) + Apple cross-builds. At the native-everywhere restructure: cargo-xwin (MSVC) or native CI runners, cargo-ndk + NDK for Android, `aarch64-unknown-linux-gnu` target. Recorded, not installed (disk budget). |

**Platform gate matrix now:** Rust workspace (macOS host + wasm32 + 3 Apple
targets via `make ffi`), Swift build/test/lint (host; sim via bundle script),
CLI (cargo tests + live smoke per lane 1.6), shell (shellcheck), CI workflow
(actionlint), contracts (citations + slices + aggregate-on-main), design tokens
(tokens-check), secrets (secret-scan).

## (a) TD-2 review gates — LANDED (register entry closed)

All stdlib-python, deterministic, compact output; in `make check` unless noted.

1. **`check-citations.py`** — every `x-source` resolves: file exists in the
   SHA-pinned vendor, lines in range (single-line citations non-empty),
   `@SHA` matches the pin, parenthetical identifiers appear in range ±3,
   circular Dokk-code citations rejected, live-observation markers honored.
   SKIPs without vendor (CI). **First run found 19 real defects** (7 circular
   realtime citations, 7 wrong-file continuations in folders, 4 drifted
   identifier ranges, 1 blank line) — all repaired with vendor evidence;
   now 290/290 OK. Also mined the missing chats `PATCH /params` `/tags`
   entries (retro finding) and fixed the `update_params` docstring: vendor
   **merges** top-level, it does not replace (`models/chats.py:991-993`).
2. **`check-wire-coverage.py`** — parses TransportRequest constructors (impl)
   vs MockTransport canned routes (tests); fails on implemented-without-test
   (R4). Reports contracted/impl/tested/pending per domain + contract-gap
   candidates. Current truth: chats 12/13, folders 20/20, pins 3/3, auths 3/4
   (approve URL is browser-side), completions 1/1, models 2/25, knowledge 1/39
   — coverage.md corrected to `partial` with counts (matrix truthfulness).
3. **`check-comment-density.py`** — ratchet, not flat threshold (median today
   0.405, p90 0.60 — TD-1 is real): existing files hold their baseline
   (+0.02 slack), **new files ≤ 0.30**. Baseline: 139 files. `--diff main`
   lane mode; `--report N` is the TD-1 worklist; `--update-baseline` after the
   TD-1 pass holds the gain.
4. **`check-frozen-files.py`** — R2 freeze globs + R1 ownership vs
   `git diff base...head`; `--domain` lane scope, `--integrator` bypass.
   Lane-scoped (merge-train + wave gate runner), not in `make check`.
5. **`check-realtime.py`** — the integrator's manual realtime J7 greps encoded
   (retro): browser markers, API-key-on-socket, CONNECT/user-join/events:chat
   payload shapes, sequence gap→Resync, redacted Debug, sid never fabricated,
   stream:true, new-chat path. 11 checks, all PASS on main. (The retro's
   "ffi/completions.rs:86-88 still fabricates" is **stale** — current code
   takes caller-supplied `Option<sid>`; remaining 1.4 work is real sid
   threading + session seam, not fabrication.)
6. **`swift-lint.sh` + shellcheck** in `make check`; **contract-check split**:
   lanes validate domain slices (`--check-domains`), aggregate freshness is
   main-only (`contract-aggregate-check`, CI main-push step) — fixes the wedge
   friction where a lane's slice edit failed `make check` on staleness it was
   forbidden to fix (R3).

## (a) Per-job skills — updated

`/lane-review` (judgment-only after the gate bundle; no root checkout of lane
branches — worktree collision incident; jq for slices; no >256KB Reads),
`/port-domain` (Read-before-Write, new gates, comment ratchet, journal
recording, nextest summary-only reading), `/merge-train` (journal-first
restart recovery; aggregate regen via chore branch; tier check against LIVE
alias map), `/contract-slice` (gate-enforced citation mechanics),
`/owui-check` (defers to the three scripts; judgment probes only),
`/checkpoint` (`make check` is the single gate source; pipefail-honest exit
codes). Plan §5.2 pipeline now `J9→J1→J2→gates→J6→J3→[J4‖J5]→gates→J7`.

## (b) Wedge transcript analysis (wf_e817762f-a5b)

14 agents, 10:59–12:58 (~2 h wall). Totals: **305 k output tokens, 15.35 M
uncached input, 31.9 M cache-read, 1243 turns, 675 tool calls, 24 tool errors.**

| Group | Agents | Wall (each) | Output tokens | Notes |
|---|---|---|---|---|
| Lane impl (chats, models) | 2 × deepseek-v4-pro | 16.5 / 19.8 min | 42 k / 29 k | 8 tool errors each-side: build TDD + fmt + **contract-aggregate staleness** |
| Lane impl (realtime, T1) | 1 × qwen4-max | 26 min | 87 k | 208 turns, 8.9 M cache-read — context-heavy |
| Rework (realtime fix) | 1 × qwen4-max | 13 min | 42 k | **ran at repo ROOT, no worktree** → file-not-found errors |
| J6 verify ×3 + reverify | 4 × deepseek-v4-pro | 8.5–9.5 min | 15–22 k each | re-read diffs + vendor; 1 StructuredOutput retry |
| J7 review ×3 | 3 × deepseek-v4-pro | 2.6–8.6 min | 4–14 k each | 1 hit **worktree-checkout collision**, 1 hit **256 KB Read cap**; realtime review user-stopped → integrator greps |
| **Restart re-runs (J6 ×3)** | 3 × deepseek-v4-pro | 129 s each | 11 k | **pure waste** — re-verified already-approved lanes, then killed |

**Findings → root fixes (all landed):**

1. **Restart re-ran approved stages** (incident 3). The harness workflow
   journal is session-scoped; the resume in the new session had no cache, so
   verify re-spawned. Fix: `scripts/wave-journal.py` — verdicts persisted in
   the **git common dir** (shared by all worktrees, survives restarts, never
   committed), keyed `<lane>:<stage>:<head-sha>`; head movement invalidates
   naturally. `wave-runner.js` starts with a haiku resume-scout and skips
   journal hits at every stage; `/merge-train` reads the journal first.
2. **J6/J7 overlap** — ~97 k output (32% of total) with both re-reading the
   same diffs/vendor files. Fix: deterministic gate bundle runs once per lane
   head (haiku gate-runner); J6/J7 prompts receive the bundle and judge only
   what scripts cannot encode; they never re-run gates.
3. **Rework agent at root** → FIX_RULES in the template: absolute worktree
   path in every Read/Edit/Bash, never create branches/worktrees, never touch
   root.
4. **Reviewer checkout collision + 256 KB Read** → lane-review mechanics
   (diff/show against refs, jq slices).
5. **Tier alias drift**: plan claimed sonnet→glm-5.4; settings actually map
   sonnet→deepseek-v4-pro (all T2/T4 agents ran there — consistent with the
   spawn params, but the plan's map was wrong). Fix: plan §5.1 corrected;
   **settings are truth**, re-read at wave start; transcript grep remains the
   verification method.
6. **Contract-check staleness friction** → `--check-domains` lane-safe mode.
7. **Write-before-Read errors** → prompt line in WORKTREE_RULES.
8. **Lane discovery cost** (cache-read 5–9 M per lane worker) → pre-cut packs
   + slices before the wave; prompts point at files, never inline them.

## (b) Optimized Wave 2a design — LANDED as executable templates

- **`scripts/workflows/precut-research.js`** (head start, plan §5.0): per
  domain J9 pack (`docs/agents/<d>.md`, haiku) → J1 slice (haiku, citation
  gate green before handoff; `x-needs-human` escalates). Agents write disjoint
  files in the root checkout on an integrator-created precut branch; no git,
  no builds. Integrator reviews, regenerates aggregate, ff-merges **before**
  the wave. For 2a-1: packs ×6 (knowledge, prompts, memories, notes, files,
  search), slices ×5 (knowledge exists).
- **`scripts/workflows/wave-runner.js`**: `pipeline()` per lane —
  impl (worktree-isolated, tier per job card) → **gate bundle** (haiku:
  `make check` + frozen-files + wasm [+ swift for ui]) → J6 judgment-only
  (sonnet-low) → J7 judgment-only (sonnet-low, reviewer). One fix round max
  per failure class, reusing the lane worktree; second failure escalates.
  Every stage journal-keyed by head sha; restart = relaunch same script+args,
  scout skips recorded work. Merges stay with the integrator (`/merge-train`).
- Scale per plan §5.0 unchanged (W1 Rust / W2 Apple / W3 verification pools,
  builds serialized by `gate.sh`, disk check before waves). T3 haiku now also
  runs gate bundles + resume scouts — mechanical work leaves the sonnet tier.
- Expected savings (estimates, to be measured in the 2a retro): restart waste
  → ~0; J6/J7 token load roughly halved (bundle vs re-derivation); lane
  discovery turns cut by pre-cut packs; gate failures caught by scripts before
  any LLM review spend.

## Verdict summary

ADOPT + installed: cargo-nextest, shellcheck, actionlint; bundled swift-format
activated; jq standardized. TD-2 closed (6 gate scripts + Makefile/CI wiring).
Skills updated (6). Workflow templates + durable journal landed. REJECT:
llvm-cov, cargo-deny, SwiftLint, pytest, typos/taplo/machete/hyperfine. DEFER:
XCUITest, cross-OS toolchains (native-everywhere restructure).

**Next (binding order):** user go → lanes 1.4 FFI streaming / 1.5b chat UI /
1.6 live verification → TD-3 minimum-working demo (macOS + iOS + CLI) →
Wave 2a on this machinery (precut first).
