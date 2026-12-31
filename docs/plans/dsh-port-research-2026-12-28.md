# DeepSeek Harness → Dokk: research report & implementation plan

Status: **Decisions resolved 2026-12-29; execution underway.** Waves 1–2 (server loop,
approvals, session events, capability domains) landed. Wave 0 DSH tokens: 2026-12-31
applied an in-scope subset (see `dsh-tokens-mapping.md`); unused DSH keys were not imported.
DeepSeek Harness was inspected at `0.4.0-rc.1` (shallow clone). Every path below is a
current, verified location.

---

## 0. Executive summary

- DSH is an **all-plugin Cordis agent harness**: server-owned turn loop, an
  append-only session event log as the single source of truth, capability seams
  (service definition / provider / consumer), and a token-only CSS visual system.
  Dokk already has the right bones (server-side loop per rule 3, Postgres+pgvector,
  multi-user auth, Rust core + UniFFI + SwiftUI + Svelte). **Port DSH's concepts,
  not its machinery** (no Cordis, no Node host, no SQLite log, no process-local
  approvals).
- The one real architecture change: **Dokk's server becomes the orchestrator**
  (tool loop, approvals, MCP, compaction, RAG) instead of deferring to an OWUI-style
  upstream loop. This **evolves contract rules 3/5 and the port plan**; the OWUI wire
  shape stays as a frozen compat floor, never as a runtime dependency.
- The cleanest split: **rocket-server owns state + loop + capabilities registry**;
  **`dokk-local` becomes the Mac capability provider** (filesystem, git, PTY, CUA);
  **iOS is a thin client** (render, prompt, approve, settings).
- The DSH "clean" look is a **quantified material formula** (near-monochrome ink +
  one blue accent, 0.5px hairlines + low-alpha elevation, `superellipse(1.5)`
  corners, 4/8/12/16/20/28 radius, system 14px type ≤500 weight, R20 settings cards).
  It ports cleanly onto Dokk's existing `tokens.json → DokkTheme.swift/tokens.css`
  pipeline; pure native SwiftUI + Svelte 5 is the right stack — **do not** introduce a
  Rust UI framework or Electron/Tauri.
- Parallel-subagent velocity is already half-built (worktrees, frozen files, domain
  ownership, deterministic gates, wave journal). Add the new domain cards + a
  DSH-port skill + a snapshot-driven UI port loop, then hand mechanical packets to
  `deepseek-flash`/`qwen3.8-flash` and reserve `deepseek-v4-pro` for seams, contracts,
  and the tool/approval/MCP core.
- The repo becomes **harness-agnostic**: one canonical instruction set (`AGENTS.md` +
  nested cards + `.agents/skills/`), with `CLAUDE.md` and the `.claude/` adapters
  removed and their procedures migrated. Any agent can work here without a
  Claude-specific entry point.

---

## 1. Architecture & feature-porting strategy

### 1.1 What DSH actually is — and what to copy vs. not

Copy the **concepts** (from the DSH runtime report):

| DSH concept | Essence | Copy? |
|---|---|---|
| Turn loop | turn → step → model → tool batch → next step; a "step" = one request + its tools | Yes (server) |
| Event log as truth | append-only `session/event`; derive model history from the log; log every model-visible input; live frames ≠ durable settlements | Yes |
| Waterfall seams | `agent/pre-step`, `agent/request-finish`, `tools/{pre-execute,execute,post-execute}` | Yes, as ordered Rust policy layers |
| Approval | fail-closed `allowed-once/rejected/cancelled/unavailable`; audit events | Yes, but make durable (see 1.4) |
| MCP | managed fleet, 2 transports, reconnect, atomic tool-gen swaps, `mcp__<s>__<t>` names | Yes (server) |
| Workspace | project → environment → ordered dirs; session follows an env id | Yes |
| Session search | derived FTS index (trigram+CJK), incremental, `hasMore` vs `complete` | Yes |
| Compaction | non-destructive shadow replacement; tool-pair boundaries; durable lock | Yes |
| Auxiliary models | per-task route (primary/auxiliary/fixed) + effort policy | Yes |
| CUA | signed out-of-process Swift helper, Unix socket, TCC-owned perms | Yes (Mac) |
| Git/forge | read-only inspect (symbolic-ref, `@{upstream}`, `remote -v`) + validated URL parse | Yes |
| Cordis/Node/TS/SQLite | dynamic plugin tree, host runtime, session log backend | **No** |
| Process-local approvals | one-shot promise-blocked, not durable/resumable | **No — improve** |

### 1.2 The one big decision: OWUI loop → Dokk loop

`CLAUDE.md` rules 3/5 currently say the agentic loop runs *in Open WebUI* and
subagents are "OWUI Workspace Models." DSH's lesson is the opposite: **the product's
own server runs the loop.** The DSH-inspired workspace requires Dokk to become the
orchestrator. Recommendation:

1. Keep the OWUI wire **shape** (`chat_id`, `id`, `stream:true`, DAG messages,
   `session_id` = socket sid) as a **frozen compat floor** for existing OWUI clients
   and for the current `dokk-owui`/`dokk-core` path.
2. Add a **Dokk-native agentic surface** under a versioned namespace
   (`/api/v1/agent/*` or extend `completions` with an opt-in `loop: true`) that
   carries tool schemas, approval ids, tool events, source/citation events, and
   compaction. Do **not** overload the OWUI `/api/chat/completions` contract with DSH
   semantics — that would break rule 4's "never invent undocumented fields" and the
   vendor-citation discipline.
3. Rewrite rules 3/5 and the port plan to state: the OWUI reference is wire-compat
   only; Dokk's server owns tool/RAG/MCP/subagent orchestration.

This is an **architecture decision (new seam)** — per R2/P6-escalate it needs your
sign-off before any lane starts.

### 1.3 Recommended target architecture

```
rocket-server (authoritative)
├─ session event log (append-only)  ── derives model history, titles, search
├─ agent loop   turn→step→model→tools, waterfalls (approval, guards, retry, log)
├─ tool registry + execution pipeline
├─ approval service (durable pending approvals)
├─ MCP manager (stdio + streamable-HTTP fleet)
├─ workspace registry (project→environment→dirs)
├─ session search (derived FTS index)   ── pgvector only as an added semantic layer
├─ compaction (non-destructive shadow replacement)
├─ auxiliary-model router (per-task model/effort)
├─ auth/users/groups/access (unchanged) + Postgres+pgvector (unchanged)
└─ knowledge retrieval (RAG) ── finally wired into the loop

dokk-local (Mac capability provider, server's local arms)
├─ filesystem: realpath, dir validation, reads
├─ git: status/diff/log/branches  +  NEW remotes/upstream/ahead-behind/GitHub URL
├─ worktree create/enter/exit
├─ PTY + Ollama (existing)
└─ CUA helper (separate signed Swift helper app, Unix socket)

dokk-core (UniFFI) → flat Dokk* records only; read/list/detail/render, never orchestrate
apple (SwiftUI) / web (SvelteKit) / dokk-cli  — render, prompt, approve, settings
```

The core, non-negotiable rule carried over from both codebases: **the server owns the
loop and the log; clients never orchestrate tools/RAG/agents** (Dokk R8 = DSH
architecture.md "clients drive agents through session-controller remotes and render
durable events + transient streams").

### 1.4 Feature-by-feature porting map

| DSH feature | Dokk home | Current state | Change |
|---|---|---|---|
| Turn loop | `crates/dokk-server/src/completions/` | single `provider.stream` (`crates/dokk-server/src/completions/routes.rs:93-96`), text-only `Delta` | replace with loop; extend `ProviderRequest`/`Delta`/parsers for tool-calls |
| Tool registry/pipeline | new `src/agent/` or `src/tools/` + `store/tools.rs` | `tools/` = `tool_servers` CRUD only | add `Tool` trait, `ToolExecutionPipeline`, pre/execute/post hooks |
| Approvals | new `src/approvals/` | none; `crates/dokk-server/src/realtime/emit.rs:98-109` snapshot emitter unused | durable `pending_approvals` table + request/decide + realtime events |
| Session event log | new `src/events/` + parallel `session_events` table | DAG `messages` with unused `output/sources/status_history/meta` | append-only event kinds (tool-call/result/approval/source/citation); keep DAG for chat threading |
| RAG | `knowledge/retrieval.rs` | `retrieve()` has **zero callers** | call from loop; inject context; persist `MessageRecord.sources` |
| MCP runtime | new `src/mcp/` domain (one MCP domain) | none (JSON-RPC/SSE client absent) | manager + 2 transports + reconnect + atomic tool swap + `mcp__s__t` naming; retire `connections.mcp` + `configs` 501s |
| Workspace | new `src/workspaces/` | none | `projects`/`environments`/`environment_resources`/`session_environment` |
| Session search | new `src/search/` | title-only client filter (`web/src/lib/stores/chatList.svelte.ts:17-23`, `DokkSidebar.swift:111-115`) | server FTS (trigram) **+ pgvector semantic** from day one; `hasMore`/`complete` |
| Compaction | new `src/compaction/` | none | shadow replacement + summary route (aux model) + token meter |
| Auxiliary models | new `src/aux_models/` (or `models/` + settings) | none | per-task route table; wire titles/compaction/translation |
| CUA | `dokk-local` + new Swift helper (deferred) | none | **deferred build**; reserve `ComputerUse` seam; adopt NOCA's five controls as loop/approval invariants |
| Git remote/upstream | `crates/dokk-local/src/git/` | status/diff/log/branches only | add remotes/upstream/ahead-behind + GitHub URL parse (port `dsh@0.4.0-rc.1 packages/experimental/forge-github/src/urls.ts:54-90`) |
| Worktree | `dokk-local` | none | create/enter/exit/restore; branch pairing |
| Remote sources | optional `dokk-local`/server | none | SSH remote connection (defer; lower priority) |

### 1.5 Boundaries: rocket-server vs. Mac helper vs. iOS

- **rocket-server** owns everything durable and every loop decision: sessions, tools,
  approvals, MCP fleet, workspace registry, search index, compaction, auxiliary
  routing, auth. It talks to the Mac helper for local capabilities only.
- **`dokk-local`** is the Mac-only capability provider (already `#[cfg(macos)]`). It
  grows: git remotes/upstream/GitHub, worktrees, and the CUA helper process. It stays
  an isolated leaf (imports no sibling crate) — the server and/or `dokk-core` call it
  through a transport, not by linking it into the server.
- **iOS** is a thin client: no filesystem/git/CUA, no orchestration; it renders the
  loop, sends prompts, answers approvals, edits settings. Workspace/Git/CUA tabs are
  macOS/web/CLI only (iOS shows read-only or hides them).

### 1.6 Pushback on existing Dokk patterns (rethink/simplify)

1. **Three overlapping connection stores.** `tool_servers`, `connections`
   (`kind IN ('openai','ollama','mcp')`), and `configs` connectors/tool_servers/machines
   (all 501). Collapse MCP into one domain (new `mcp/` or `tools/`), retire the
   `connections` `mcp` kind, and mark the 501 `configs` rows as dead-ends to remove.
2. **OWUI-era "Workspace Models" subagents (rule 5) is the wrong abstraction now.**
   DSH has a first-class subagent/team capability seam. Move to server-owned subagent
   sessions with per-agent scopes; keep OWUI "Workspace Model" ids only as a compat
   mapping, not the model.
3. **DAG-only message table is too thin for a tool loop.** The `parentId/childrenIds`
   DAG is fine for chat threading, but tool/approval/source events need an append-only
   event log (they have ordering, settlement, and shadow semantics the DAG doesn't
   express). Add a parallel `session_events` table rather than contorting `messages`.
4. **`dokk-owui` is OWUI-shaped and shouldn't carry the DSH concepts.** Keep it as the
   OWUI-compat client; add a new Dokk-native resource/FFI layer for the agentic
   surface so wire types never cross UniFFI (P2) and the layer direction stays
   checkable.
5. **`retrieve()` existing with zero callers is a smell.** RAG should be wired into the
   loop in the same wave as the tool loop, not bolted on later — otherwise knowledge
   indexing ships but never surfaces.

### 1.7 CUA provider options: DSH native helper vs. NVIDIA NOCA

**NOCA = NVIDIA-Labs Open Computer Agent** — an open-source *research framework* for
secure computer use ([docs](https://docs.nvidia.com/noca/docs/overview),
[code](https://github.com/NVIDIA/NOCA), [five-controls write-up](https://research.nvidia.com/ai-security/five-controls-help-keep-computer-use-agents-within-scope)).
It separates three domains: an **operator host** (CLI, OpenShell gateway, Docker
sandbox runtime, inference router, host relay), an **agent sandbox** (OpenShell), and a
**target** running three controllers — **computer** (AX/AT-SPI/UIA + capture),
**browser** (browser-use + CDP), **terminal** (persistent shell + filesystem) — over
authenticated HTTPS APIs. Three modes: Native (NOCA agent), Codex, Lite.

NOCA's real contribution is its **five security controls**, which are model-agnostic:
separation of authority (credentials never in the sandbox; relayed calls signed and
bound to exact args), observation-bound actions (actions carry the observation id/version
and preflight focus/geometry/occlusion), reconciliation instead of replay (record
in-flight before dispatch; uncertain outcomes resolved from fresh observation, never
replayed), exact-call approvals (approval bound to the exact call + args + observation,
invalidated if the target changes, single-use), and evidence-gated completion (success
only when each requirement cites an eligible recorded observation and no action is
unresolved).

**How it fits Dokk:**

1. **As a CUA provider behind the seam, not as the plan.** NOCA's controllers can back a
   `ComputerUse` capability seam for remote/sandboxed targets. It is *not* a drop-in
   library — it imposes Docker + OpenShell + TLS + target-VM/controller infra and is a
   research framework. The DSH-style local signed Swift helper stays the lighter first
   cut for local Mac CUA.
2. **As security invariants for the loop/approvals.** NOCA's controls validate and
   sharpen our §1.4 durable-approval design: make approvals exact-call (args + a state
   token/observation version), invalidate on target change, single-use; reconcile
   uncertain effects instead of replaying; keep credentials host-side. We should adopt
   these as invariants for tool execution regardless of whether we ever ship CUA.
3. **As a remote-target execution pattern.** Operator-host / sandbox / target maps onto
   rocket-server / tool runtime / `dokk-local`; relevant if Dokk later adds shell/browser
   tools on remote machines. Defer the infra; borrow the model.

**Recommendation:** keep CUA provider-pluggable and defer the build; adopt NOCA's five
controls as tool-loop/approval invariants now; treat NOCA controllers as an optional
later provider for remote or sandboxed targets.

### 1.8 T3 Code — provider-agnostic control plane (best-of synthesis)

T3 Code ([t3.codes](https://t3.codes), MIT) is a **control plane, not a harness**: it
drives external ACP agents (Claude Code, Codex, Grok Build, OpenCode, Antigravity,
Kiro, Pi, Muse Code, fx, GitHub Copilot, or any [ACP](https://agentclientprotocol.com)
agent) through one interface across desktop / web / iOS / Android, with a host-vs-clients
split and remote-first access (T3 Connect over LAN/Tailscale). Adopt these, mapped to Dokk:

1. **ACP connectors** — extend Dokk's `Provider` seam to drive external ACP agents
   alongside direct LLM providers (OpenAI/Ollama) and the native loop; a new `connections`
   kind `acp` (registry agent or a local command like `dsh --profile acp`).
2. **Model picker** — provider→model→options, models auto-reported by the backend,
   custom models, queued mid-thread switching, per-provider/per-model remembered options.
3. **Native mobile remote-control** — Dokk's iOS/Android app becomes a full remote
   (approve steps, review PRs, steer threads, browse files, git, terminal, diffs) over a
   pairing/Tailscale link to the server.
4. **Devices** — control iOS simulators / Android emulators (computer-use on mobile
   targets, complementing desktop CUA).
5. **Source-control + secrets connectors** — GitHub/GitLab/Forgejo/Bitbucket/Azure
   DevOps/Linear/Jira and 1Password references (extends `forge` + credentials).
6. **Permission modes** — Supervised / Auto-accept edits / Auto / Full access per thread
   (already covered by durable approvals + NOCA controls + sandbox modes).

**Synthesis:** Dokk keeps its server-owned loop (DSH) + security controls (NOCA), and
adds T3's provider-agnostic connectors, model picker, native mobile remote-control, and
device control. The loop stays Dokk-owned; external ACP agents are *additional backends*
behind the same seam, not a replacement for it.

---

## 2. UI & design-system porting pipeline

### 2.1 Stack recommendation (and what to reject)

**Keep pure native SwiftUI (macOS 26 / iOS 26) + Svelte 5 + `tokens.json` codegen +
Rust/UniFFI state.** This is already Dokk's stack and it is the fastest path to
"silky-smooth native animations."

Reject, with reasons:
- **Rust UI frameworks** (iced/egui/Slint/Dioxus): throw away the mature SwiftUI +
  Svelte investment, can't match native macOS/iOS animation, and fork the design
  system a third way.
- **Electron/Tauri desktop**: DSH uses Electron because it has one web app; Dokk
  already has a *better* native macOS app. Adding Electron duplicates the client.
- **Rust/UniFFI *state* is still right**: server-owned state mirrored through flat
  `Dokk*` records + `@Observable` view models is exactly what `apple/AGENTS.md` and
  `dokk-swiftui` already mandate. Keep the UniFFI boundary; don't push UI state into
  Rust.

### 2.2 The DSH look, quantified (the "material formula")

From the UI report — the values that make DSH feel clean:

- **Ink, not color.** Base `#fff` light / `#151517` dark; three lifted layer ramps
  (white in light, bluish-gray `rgb(35,35,36)/(44,44,46)/(53,54,56)` in dark).
- **One blue accent** reserved for send/links/focus (`#4176E6` light / `#7AAAFF` dark);
  primary buttons and switch tracks are **monochrome ink**.
- **0.5px hairlines** (`--dsh-hairline-width`, DPR-aware) + **low-alpha elevation
  shadows with the stroke baked in**; elevated surfaces set `border: 0`.
- **`superellipse(1.5)` corners** globally; radius scale 4/8/12/16/20/28; full-round
  shapes pair `corner-shape: round`.
- **System-first type**: 14px/22 base, 13px rows, 11px captions, weights **≤500** in
  feature UI; SF Mono/JetBrains Mono code; Montserrat only for brand.
- **Settings card** = R20, 0.5px stroke, `bg-layer-2` fill, 16px rows, 0.5px internal
  dividers.

### 2.3 Token pipeline changes

Dokk's `design/tokens.json` already has the right *categories* (color/spacing/radius/
motion/elevation/component). What's missing to host the DSH look (gap-scan §7):

1. **Semantic status roles** — success/warn/danger/info exist only as primitives; add
   `status.*` semantic aliases (light+dark) so `DokkBadge` stops borrowing unrelated
   roles (`toolEventSurface`/`citationSurface`/`buttonDestructiveBg`).
2. **DSH palette values** — extract the three-tier model (static → semantic alias →
   surface-specific) from `ui-theme/src/styles/design-platform.css` into Dokk's
   `color.semantic`/`color.component` (DSH has no JSON — the CSS is the authority).
3. **Code/diff/terminal/selection tokens** — `code-diff-*`, `file-diff-*`, syntax
   highlight, terminal scrollbar, selection.
4. **Native Swift elevation** — today `elevation.shadow` is CSS-only strings; SwiftUI
   views use no shadow. Add a Swift shadow abstraction (or map to `.shadow`/material).
5. **Radius `superellipse`** — add a `cornerShape` token (web `corner-shape:
   superellipse(1.5)`; SwiftUI `UnevenRoundedRectangle`/`Continuous`-style curvature
   where macOS 26 supports it) and a `corner-shape: round` pairing rule.
6. **Component anatomy for the new controls** — dialog, tabs, menu/dropdown, tooltip,
   toast, badge, switch, slider, approval-card, tool-call-card, diff.
7. **TS export (optional)** — today there's no TypeScript token export; Svelte consumes
   CSS vars directly (fine), skip unless it earns its keep.

`tokens.json` is R2-frozen (integrator-only) — the extraction is a single integrator
change, then `make tokens` regenerates both outputs.

### 2.4 Repeatable porting pipeline

`tokens.json` (authority) → `scripts/gen-tokens.py` → `DokkTheme.swift` + `tokens.css`
is the existing, byte-stable pipeline. Add a **component-spec → codegen → snapshot**
layer so each DSH component ports consistently:

1. Add a `design/components/` (or extend `tokens.json` `component`) spec per primitive
   (Button/Input/Switch/SegmentedControl/Pill/Tag/Menu/Modal/Tooltip/Toast/StateDot/
   DisclosureRow/SettingsForm), listing variants/sizes/radius/states.
2. Extend `gen-tokens.py` to emit SwiftUI + Svelte **skeletons** for those specs (not
   full behavior — behavior stays hand-written in the owning app).
3. Snapshot the ported view: SwiftUI offscreen render (`apple/Tests/DokkSharedTests/
   Snapshot/`, already works) + web Playwright screenshot (new `web/tests/*.spec.ts`).
4. **Fix the record loop**: `assertViewSnapshot` exposes no `record:` arg and there is
   no `make snapshot` target; add a one-command record target and per-component
   (not monolithic gallery) baselines. Add a `make snapshot` / `make snapshot-record`.

### 2.5 Settings surface plan

DSH uses **one modal shell + ordered section registry** (824×800, 212px nav rail, 40px
R12 nav cells, R28 panel, `<768px` full-viewport + horizontal strip). Reuse that
composition (not the Cordis slot machinery):

- **Web**: new `web/src/routes/settings/` with a section list; each section = an
  ordered group of R20 cards with 16px toggle/row/field items.
- **Apple**: a DSH-style settings modal/sheet (macOS sheet/window, iOS full-screen
  cover) using the same 824×800 section shell and shared `Dokk*` records — **not** a
  native Settings window, so every client looks the same.
- Tabs/sections: **Account** (profile, password, API keys), **Appearance** (theme +
  font size), **Models**, **MCP / Connectors**, **Workspaces / Git** (macOS/web),
  **Computer Use** (macOS), **Administration** (Users, Groups & access, Admin config —
  admin-only).
- Backend gaps to fill first (gap-scan §6): model `users.settings` jsonb, implement
  the 501 self-settings/status/variables/profile routes, fix `group_ids` always-empty,
  and surface `auths/api_keys`, `groups/*`, `tools/servers`, `connections/*`, `models`
  through the UI.

### 2.6 Port order (highest visual ROI first)

1. Tokens + CSS guards (color/radius/elevation/hover/focus/corner-shape).
2. `ui-primitives` anatomy (Button/Input/Switch/SegmentedControl/Pill/Tag/Menu/Modal/
   Tooltip/Toast/StateDot/DisclosureRow/SettingsForm).
3. Settings shell + cards (R20 card + 16px rows + toggle rows + staged forms).
4. AppFrame/sidebar (280px sidebar, paint-inset rows, three-column shell).
5. Workspace/session list (workspace groups, 32px rows, hover actions, pending dots).
6. Composer + chat (centered column, process rows, tool cards, shimmer).
7. Approval card (R20 warn-bordered takeover, Enter/Esc).

Port the **styling gates too**: Dokk already has `check-ui-tokens.py`/`check-contrast.py`;
add DSH-style `color-token`/`radius`/`corner-shape`/`elevation`/`hover`/`focus` scans so
68-file-equivalent drift can't regress the look.

---

## 3. Repo setup, skills & parallel-subagent workflow

### 3.1 Repo organization additions

- **Harness-agnostic instruction set (W0-F):** one canonical home — root `AGENTS.md` →
  `docs/agents/_playbook.md` + `docs/agents/_invariants.md`, nested `AGENTS.md` cards,
  and `.agents/skills/<name>/SKILL.md`. No `CLAUDE.md`, `.claude/`, `.cursorrules`,
  `copilot-instructions.md`, etc. A harness that needs a pointer gets a one-line import
  that resolves to `AGENTS.md`, never a second source. Cards/skills carry no model names
  or tool lists.
- Extend `docs/agents/_invariants.md` + root `AGENTS.md` + crate cards for the new
  domains: `agent` (loop), `approvals`, `mcp`, `workspaces`, `search`, `compaction`,
  `aux-models`, `forge` (git remotes/upstream/GitHub/worktree). Each domain owns the
  same disjoint slice pattern the server already uses:
  `src/<domain>/**` + `src/store/<domain>.rs` + `src/infra/<domain>_{pg,mocks}.rs` +
  `docs/api/domains/<domain>.json`.
- Keep the frozen set and add the new tables' migrations as forward-only
  integrator/`migrations` lanes.
- Add `docs/api/domains/{agent,approvals,mcp,workspaces,search,compaction,aux-models,forge}.json`
  **contract-first** (R3) before client code, with `x-source` citations to DSH paths
  (recorded observation) for the Dokk-native surface.

### 3.2 Skills to add

- `dokk-dsh-port` — how to port one DSH concept/component into Dokk: find the DSH
  source, map to the owning crate/app, extract tokens, write the R6 stub first, snapshot
  the view. Include the material formula + radius/type/color contract from §2.2.
- Extend `dokk-ui`/`dokk-swiftui` with the DSH visual contract (0.5px hairlines,
  `superellipse`, ≤500 weights, monochrome-primary + blue-accent rule, R20 card rows).
- `dokk-forge` — git remotes/upstream/GitHub URL parsing rules (port of
  `dsh@0.4.0-rc.1 packages/experimental/forge-github/src/urls.ts:54-90`: validate owner/repo/PR before inlining into
  `gh`/API/GraphQL).

### 3.3 Contract + fast-verification per packet

Each work packet ships with its own fast lane gate so subagents don't run the full
`make check` blindly:

| Packet kind | Fast verification |
|---|---|
| Rust server domain | `cargo test -p dokk-server` + flow tests; `make test-db` only when touching PG |
| Rust `dokk-local`/git | `cargo test -p dokk-local` |
| FFI | `make ffi` + `swift build --package-path apple` |
| SwiftUI component | `swift build` + `swift test` + one snapshot baseline |
| Svelte component | `npm run check` + `npm run build` + one Playwright screenshot |
| Tokens | `make tokens` + `make tokens-check` + `check-ui-tokens` + `check-contrast` |
| Contract slice | `make contract-check` + `check-citations` |

### 3.4 Model sizing (strong orchestrator vs. fast subagents)

- **Strong (`deepseek-v4-pro` / `qwen3.8-max`)** — the integrator and any packet that
  touches a seam or cross-cutting contract: the loop rewrite, tool registry/pipeline,
  durable approvals, MCP manager, compaction, workspace spec, token extraction, and all
  `_invariants.md`/contract-slice changes.
- **Fast (`deepseek-flash` / `qwen3.8-flash`)** — mechanical, well-specified packets:
  Git URL parsing port, git remotes/upstream methods, per-domain wire-shape tests,
  SwiftUI/Svelte primitive porting + snapshot baselines, settings row/card components,
  FTS index schema + query. Give fast agents the exact DSH file:line, the Dokk owning
  file, and the acceptance gate; they should never invent seams or contracts.

### 3.5 Wave-by-wave roadmap (job cards)

> Wave-level checkpoint = one operator approval naming all lane merges + push, per the
> existing checkpoint rule. No lane starts before the §1.2 architecture sign-off.

| Wave | Theme | Packets | Model | Gate |
|---|---|---|---|---|
| **0 — Foundation** | Contracts + tokens | W0-F agent-agnostic instruction set · W0-A architecture/rule amendment · W0-B agentic contract slices · W0-C token extraction · W0-D domain cards + skill · W0-E domain scaffolding (details in §5) | Strong (F,A,B,C); Fast (D); integrator (E) | `make contract-check` + `tokens-check` + `agents-check` + `scaffold-check` |
| **1 — Server loop core** | Loop + approvals + events | (a) turn loop in `completions` + provider tool-call parsing; (b) tool registry + execution pipeline; (c) durable `pending_approvals` + request/decide + realtime events; (d) append-only `session_events` + migration; (e) wire RAG `retrieve()` into the loop | Strong (a,b,c,d) / Fast (e + wire tests) | `cargo test -p dokk-server` + `make test-db` + `server-smoke` |
| **2 — Capabilities** | MCP, workspace, search, compaction, aux | (a) MCP manager (2 transports, reconnect, atomic swap, `mcp__s__t`); (b) workspace registry (project→env→dirs); (c) session search FTS index + stream; (d) compaction shadow-replacement + token meter; (e) auxiliary-model router | Strong (a,d,e) / Fast (b,c + tests) | per-domain tests + `test-db` |
| **3 — Native capabilities** | Git/forge + CUA | (a) git remotes/upstream/ahead-behind + GitHub URL parse + worktree (Fast); (b) CUA signed helper app + Unix socket + AX/ScreenCaptureKit (Strong); (c) `dokk-local`/`dokk-core` wiring + FFI `mcp`/`search`/`git` fill-in | Fast (a,c) / Strong (b) | `cargo test -p dokk-local` + `make ffi` + `swift test` |
| **4 — UI system** | Tokens → primitives → chrome | (a) primitives (Button/Input/Switch/SegmentedControl/Pill/Tag/Menu/Modal/Tooltip/Toast/StateDot/DisclosureRow/SettingsForm) in SwiftUI + Svelte; (b) styling gates; (c) settings shell + cards; (d) AppFrame/sidebar + workspace list; (e) composer/chat + approval card + tool cards | Fast (a,c,d) / Strong (b,e) | `make check` + snapshot/web-screenshot + `web-check` |
| **5 — Integration + Settings** | Full surface + wiring | (a) Settings tabs (Account/Appearance/Models/MCP/Workspaces-Git/CUA/Administration); (b) fill 501 self-settings/status/variables + `users.settings` + group_ids; (c) FFI flat-record wiring for agentic surface; (d) snapshot/web visual baselines + record target | Fast (a,b,d) / Strong (c) | `make check` + `test-db` + `web-check` + `swift test` |

---

## 4. Resolved decisions (2026-12-29)

| # | Decision point | Resolution |
|---|---|---|
| 1 | Architecture | Dokk's server becomes the orchestrator. Keep the OWUI wire shape as a frozen compat floor; add a Dokk-native agentic namespace. |
| 2 | Event log | Add a parallel append-only `session_events` table; keep the message DAG for chat threading. |
| 3 | MCP | One MCP domain; collapse `tool_servers` + `connections.mcp` + the `configs` 501s; retire the rest. |
| 4 | Search | FTS/trigram **and** pgvector semantic from day one. |
| 5 | Settings chrome | One unified DSH-style modal/section shell on web **and** Apple (not a native Settings window). |
| 6 | Wave 0 | Land contracts + tokens + skills first; no feature lanes before. |
| 7 | CUA | Defer the build; reserve the `ComputerUse` seam; adopt NOCA's five controls as loop/approval invariants. |
| 8 | Repo agent surface | Harness-agnostic: canonical `AGENTS.md` + nested cards + `.agents/skills/`; remove `CLAUDE.md` + `.claude/` adapters; migrate useful commands/agents to skills; update refs + gate. |

### 4.1 Rule/contract amendments that follow (owned by W0-A)

- **Rule 3** — the loop is Dokk-owned; OWUI `/api/chat/completions` stays a frozen wire-compat surface.
- **Rule 5** — subagents become server-owned subagent sessions; OWUI Workspace Models are a compat mapping only.
- **Rule 4 / citations** — allow recorded design-reference citations to DeepSeek Harness (`dsh:<path>:<lines> @ 0.4.0-rc.1`) for Dokk-native fields, alongside `vendor/open-webui` and live observations; extend `scripts/check-citations.py`.
- OWUI "floor, not ceiling" wording narrowed to **wire-compat floor**; DSH adopted as the **agentic reference**.
- New domain ownership map (agent/approvals/mcp/workspaces/search/compaction/aux-models/forge) mirrored into `_invariants.md` + `AGENTS.md`.
- **Harness-agnostic instruction set** — `AGENTS.md` + nested cards + `.agents/skills/` are the only instruction sources; `CLAUDE.md`/`.claude/` are removed; add a gate rejecting harness-specific agent files.

---

## 5. Wave 0 packet specs

Goal: land every foundation later waves depend on — **no feature code**. Wave 0 is
deliberately strong-model-heavy (it sets contracts and tokens); fast lanes start in
Wave 1. Each packet is one branch/worktree, one owner, one gate. Frozen files
(`lib.rs`/`mod.rs`/`Cargo.toml`/`Makefile`/`ci.yml`/`scripts/**`) are integrator-only.

| Packet | Deliverable | Owner model | Depends | Gate |
|---|---|---|---|---|
| **W0-F** | Agent-agnostic instruction set: `AGENTS.md` canonical · remove `CLAUDE.md`/`.claude/` · migrate skills · update refs + gate | Strong (structure) / Fast (refs) | — (first) | `make agents-check` + `make check` + grep audit |
| **W0-A** | Architecture + rule/citation amendments | Strong (operator-reviewed) | W0-F | `make check` + operator sign-off |
| **W0-B1** | Contract slices: `agent`, `approvals` (+ session-event/tool shapes) | Strong | W0-A | `make contract-check` + `check-citations` |
| **W0-B2** | Contract slices: `mcp`, `workspaces`, `search`, `compaction`, `aux-models`, `forge` | Strong | W0-A | `make contract-check` + `check-citations` |
| **W0-C** | DSH token extraction + `make tokens` | Strong / design owner | — (parallel) | `make tokens-check` + `check-contrast` + `check-ui-tokens` |
| **W0-D** | Domain cards + `dokk-dsh-port` skill + records | Fast | W0-A | `make agents-check` |
| **W0-E** | Scaffold new domains + integrator-wire frozen files | Integrator | W0-B, W0-D | `make scaffold-check` + `make check` |

### W0-F — Agent-agnostic instruction set
- **Owns:** `AGENTS.md` (root, canonical entry), `docs/agents/_playbook.md` (new home of the former `CLAUDE.md` content), `docs/agents/_invariants.md`, `README.md`, `SPEC.md`, `docs/api/domains/*.json` (rule references only), `scripts/check-agents-docs.py`, `scripts/check-realtime.py`, `.gitignore`, `.claude/**` (delete), `scripts/workflows/**`.
- **Do:** move `CLAUDE.md` content to `docs/agents/_playbook.md`; delete `CLAUDE.md` and tracked `.claude/commands` + `.claude/agents`; migrate commands → `.agents/skills/<name>/SKILL.md` and agents → harness-neutral role briefs (drop `model`/`tools` frontmatter); retire or port `scripts/workflows/*.js` (Claude Code workflow scripts) and replace `$CLAUDE_JOB_DIR` in `docs/agents/live-verify.md`; move lane worktrees from `.claude/worktrees/` → `.worktrees/` (gitignored); update every current-state reference (`README`, `SPEC`, `_invariants`, contract slices, code comments, gates, workflows); retarget `check-agents-docs.py` (no `.claude/agents`; check `.agents/skills` + cards) and add a guard rejecting tracked harness-specific files (`CLAUDE.md`, `.claude/`, `.cursorrules`, `.cursor/`, `copilot-instructions.md`, `.windsurfrules`, `.aider*`, `GEMINI.md`). Historical `docs/plans|process|spikes` stay as history.
- **Accept:** `make agents-check`, `make check`, `git ls-files` shows no `CLAUDE.md`/`.claude/`; `git grep CLAUDE.md` hits only historical notes.

### W0-A — Architecture & rule/citation amendment
- **Owns:** `docs/agents/_playbook.md` (the former CLAUDE.md), `docs/agents/_invariants.md`, `docs/architecture.md`, `docs/plans/full-client-port.md`, `scripts/check-citations.py`.
- **Do:** the §4.1 amendments; add the agentic-namespace + compat-floor model; add the new domains; add the DSH design-reference citation convention.
- **Accept:** gates green; operator reads the rules diff before merge. No code besides the citation checker.

### W0-B1 — Core agentic contract slices
- **Owns:** `docs/api/domains/{agent,approvals}.json` (agent slice carries turn/step/session-event/tool-call/tool-result shapes; approvals carries request/decision/audit).
- **Do:** define the Dokk-native `agent` surface: turn → step → tool loop, session events, tool registry/execute, approval request/decide, stream frames vs durable settlements. Every field cites `dsh:<path>:<lines>` or a recorded observation. Do **not** touch the OWUI `/api/chat/completions` schema.
- **Accept:** `make contract-check`, `check-citations`; flow-test stubs named (implemented in Wave 1).

### W0-B2 — Capability contract slices
- **Owns:** `docs/api/domains/{mcp,workspaces,search,compaction,aux-models,forge}.json`.
- **Do:** MCP server CRUD/status/tool discovery/exec + transports; workspace project→environment→dirs + session-environment; search query/stream (`hasMore`/`complete`, FTS+semantic); compaction triggers/events; aux-model per-task route; forge remotes/upstream/GitHub recognition + worktree.
- **Accept:** same as B1.

### W0-C — DSH tokens
- **Owns:** `design/tokens.json`, `design/tokens.schema.json`, `scripts/gen-tokens.py`, `apple/Shared/Theme/DokkTheme.swift`, `design/generated/tokens.css`.
- **Do:** extract the DSH three-tier palette + semantic status + code/diff/terminal/selection + elevation + `superellipse` corner token + the new component anatomy; regenerate. Keep existing Dokk themes working.
- **Accept:** `make tokens` idempotent, `make tokens-check`, `check-contrast`, `check-ui-tokens`.

### W0-D — Cards, skill, records
- **Owns:** new `docs/agents/<domain>.md` cards, `.agents/skills/dokk-dsh-port/SKILL.md`, root `AGENTS.md` nested-card table, `docs/agents/_records.md`.
- **Do:** write the domain cards (R1 ownership), the port skill (material formula + DSH file→Dokk target map), pre-declare the new flat `Dokk*` records.
- **Accept:** `make agents-check`.

### W0-E — Scaffold + wire
- **Owns:** shell-created stubs via `scripts/scaffold-domain.py` for the new domains + frozen wiring (`lib.rs`/`mod.rs`/`app.rs`/`app_routes.rs`, `Cargo.toml` if a crate is added) — integrator only.
- **Do:** run the scaffolder per domain, wire the frozen inserts from its checklist, commit the wiring in one integrator commit, then full re-gate.
- **Accept:** `make scaffold-check`, `make check`, `cargo test --workspace`.

### Launch order
1. W0-F first (instruction set), with W0-C in parallel.
2. W0-A after W0-F.
3. W0-B1/B2 after W0-A.
4. W0-D after W0-A; W0-E last (depends on B + D).

After Wave 0 merges, Wave 1 (server loop core) goes live with strong + fast lanes per §3.5.
