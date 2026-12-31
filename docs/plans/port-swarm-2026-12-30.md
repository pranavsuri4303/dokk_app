# Dokk porting swarm: T3 Code + capability slices, UI agents, token/context budget

Status: **Reconciled 2026-12-31** against `main` @ `361b8d2` (v0.2.0). Companion to
`t3-code-port-map.md` (what to port/adapt/skip), `smart-subagents.md`
(dispatch protocol), `dsh-port-research-2026-12-28.md` (domain map).
Historical wave notes in §§13–15 stay as landed records; §16 is the live
two-wave web design-system queue.

## 1. Baseline: landed vs open

| Area | Landed | Open (this plan) |
|---|---|---|
| Server loop | turn→step loop, tool registry seam, RAG, session events, durable approvals (+ decision bus), offline demo provider, ACP connector v2 + demo agent + permission modes (request-scoped) | tool registry registration for MCP; ACP v1 fallback/reconnect/cancel/session resume; registry + real agents; mode persistence + auto-accept-edits path containment; per-thread model options/queued switching |
| Capability domains | MCP registry CRUD/status; workspaces CRUD/resources; lexical session search; compaction records; aux-model routing over prefs | MCP live stdio/HTTP client + status union + `mcp__<server>__<tool>`; workspace↔session association; pgvector semantic + hybrid search; compaction summarizer/token meter/shadow replacement; aux catalog/effort + loop/compaction consumption |
| Forge | — | `dokk-local` remotes/upstream/ahead-behind/GitHub URLs + worktree create/enter/exit; contract slice |
| UI | chat shell, sidebar (T3-inspired), streamed chat, basic model dropdown, permission-mode selector, approval card + decide, tool rows, provider dialog, five dark themes, unauthenticated `/gallery`, file tree/preview/diff | settings section shell, complete gallery, richer model selector, stable populated demo account, build timing baseline. Out of this two-wave push: terminal, CUA, Apple UI implementation, command palette, MCP/workspaces/search/compaction settings surfaces |
| Apple | chat/sign-in/gallery/UniFFI bridge | remote client parity later (optional; web first) |
| Release | local `make release`, demo, screenshots | versioning + tag release + auto-deploy (see `release-ops-2026-12-30.md`) |

## 2. Swarm roles & rules

| Role | Model tier | Count | Owns |
|---|---|---|---|
| Integrator (lead) | strong | 1 | seams, contract slices, frozen files, `StoreSet`/router wiring, migrations, merges, final gates, release checks |
| Server lane | strong (seams) / fast (mechanical) | 2–4 parallel | one domain slice: files + contract + card + tests |
| UI lane | **fast** (`deepseek-flash`) | 6–8 parallel (2 batches) | one component/screen slice + store/API + tests + screenshots |
| UI critic | **fast** | 1 per UI lane or batched | `read_image` screenshots + source → ranked issues, token-only fixes |
| Research / reference | fast | 1–2 | T3 Code / DSH / OWUI source + screenshot extraction, port notes |
| Operator | human | 1 | approvals, secrets/accounts, sudo/TTY, merges/push approval |

Inherited from `smart-subagents.md` and `_invariants.md`: lanes work in
worktrees; **lanes never commit/merge/push**; disjoint write scopes; contract
slice before client code; R6 stubs first; fast-lane gate; wave-level checkpoint
with explicit operator approval; `gh` only in operator TTY. Subagent concurrency
cap: 8 running at once — keep 1 slot for the integrator and batch lanes.

## 3. Token & context management

**Tier rule:** cheap `deepseek-flash` for UI ports, screenshots/critique,
reference research, tests, docs, mechanical wire tests; `deepseek-v4-pro` only
for seams, contract changes, core engines, release/CI design, integration.
Never use a strong model for a mechanical component; never let a cheap lane
invent a contract or touch a seam.

**Context pack (every lane prompt, ≤ ~1 page):**
1. One-sentence goal + definition of done.
2. Owned files (exact globs; write scope) + allowed read files (≤8 paths).
3. Reference: screenshot paths / T3 or DSH `file:line` / existing component API.
4. Acceptance gates (exact commands) + what to report.
5. Do-not: no new deps, no contract/seam changes, no edits outside scope, no
   commits, no whole-repo reads, tokens only (`var(--dokk-*)`), P4 states.
6. Stop rule: after 2 failed builds, stop and report the error; don't thrash.

**Budgets (soft):** UI lane ≤ ~40k context / 2 build loops; critic ≤ ~10k;
research ≤ ~30k; strong lane ≤ ~80k; one worktree + one branch per lane if it
needs git state. Track wave notes in `scripts/wave-journal.py`; write only
deltas, links, hashes, and gate results — not transcripts.

**Reuse artifacts, not context:** `AGENTS.md` cards, `docs/api/domains/*.json`
(use `jq`; never load huge JSON wholesale), `docs/screenshots/`,
`t3-code-port-map.md`, contract/coverage matrix. Reference by path instead of
copying. UI feedback uses screenshots (vision), not pasted CSS dumps.

**Prompt templates** (copy-paste):

*UI lane:* `You own <files>. Goal <screen/feature>. Read <refs/screenshots>.
Implement with existing atoms/stores only; tokens only; no new deps; loading/
empty/error + a11y. Run: cd web && npm run build && npm run check && npm run
lint && npm run audit:computed-styles; then screenshot via
SHOT_OUT=<dir> node scripts/ui-screenshots.mjs (or a focused spec). Report:
files changed, gate output, screenshot paths, unresolved issues. Do not edit
files outside <globs>, do not commit.`

*Critic:* `read_image <screenshots>; read <svelte files> + tokens.css.
Rank the 3–5 biggest visual issues (evidence), then give token-only fixes
(exact tokens/selectors). No code edits; <350 words.`

*Server lane:* `Own <slice files>. Contract slice <docs/api/domains/x.json>
first; read docs/agents/x.md + AGENTS cards. Implement behind the existing
seam; flow tests happy + negative; PG tests via require_db!. Gate: cargo test
-p dokk-server → make test-db → make server-smoke. Report file:line + test
names. Do not touch shared wiring (app.rs/lib.rs/mod.rs/StoreSet) or commit.`

## 4. Server slices (parallel, disjoint)

**Integrator-only shared files:** `src/app.rs`, `src/app_routes.rs`, `src/lib.rs`,
every `mod.rs`, `Cargo.toml`, migrations (`migrations/`), `StoreSet`/`AppState`,
`scripts/**`, `Makefile`, `.github/**`. Slices own the rest. Contract + card +
tests first. Migrations go through one integrator migration lane per wave.

| # | Slice | Owned files | Contract | Depends | Tier | Wave |
|---|---|---|---|---|---|---|
| S1 | MCP live client | `src/mcp/**`, `src/store/mcp.rs`, `src/infra/mcp_*`, `docs/agents/mcp.md` | `docs/api/domains/mcp.json` | S2 tool registration, approvals | strong | A |
| S2 | Tool registry/MCP tools | `src/agent/tool.rs`, `src/agent/**` (registration hook), wire tests | `mcp.json`, `agent.json` | S1 | strong | A |
| S3 | Workspace↔session | `src/workspaces/**`, `src/store/workspaces.rs`, `src/infra/workspaces_*` | `workspaces.json` | chat meta / session env | fast | A |
| S4 | Semantic search | `src/search/**`, `search_pg*`, `knowledge/embedder` reuse | `search.json` | embedder config | strong | A |
| S5 | Compaction summarizer + token meter | `src/compaction/**`, `compaction_pg*` | `compaction.json` | S6 aux route | strong | A |
| S6 | Aux catalog + consumption | `src/aux_models/**`, `aux_models_*` | `aux-models.json` | provider catalog | fast | A |
| S7 | ACP runtime/registry/reconnect | `src/acp/**`, `scripts/demo-acp-agent.mjs` | `agent.json`/new `acp.json` | approvals bus, realtime | strong | B |
| S8 | Permission modes persist + path policy | `src/acp/runtime.rs` (policy), chat meta fields, `docs/agents/agent.md` | `agent.json` | S7 | strong | B |
| S9 | Model options + queued switching | `src/acp/**` configOptions, `completions/routes.rs` request opts | `models.json`/`agent.json` | S7 | strong | B |
| S10 | Forge / worktrees | `crates/dokk-local/src/git/**`, `crates/dokk-core` FFI records | `forge.json` | `dokk-core` | fast/strong | D |
| S11 | Realtime tool/approval/status | `src/realtime/**`, `src/completions/sse.rs` message events | `realtime.json`/`agent.json` | S2/S7 | strong | B |
| S12 | Providers/connections discovery | `src/connections/**`, `src/models/**`, provider resolution | `connections.json`/`models.json` | — | strong | B |

Wave **A** (engines) = S1–S6 in parallel: 3 strong (S1, S4, S5) + fast (S3, S6)
+ S2 wired by integrator; gate: `cargo test -p dokk-server` + `make test-db` +
`make server-smoke` + schema-check. Wave **B** (control plane) = S7–S9, S11,
S12: 3 strong + 1 fast; gate same + ACP E2E (approve/reject/auto modes).
Wave **D** = S10 + forge FFI + Apple wiring. Each slice must include flow tests
(multi-step happy + replay/expiry/ownership negatives) and PG-gated store tests
when it touches storage.

## 5. UI swarm slices

Targets are T3 Code control-plane surfaces adapted to Dokk's chat-first app;
references: `t3-code-port-map.md` (T3 file pointers + DSH/OWUI notes),
`docs/screenshots/`, `web/AGENTS.md`, `.agents/skills/dokk-ui`. All slices:
existing atoms/stores only, tokens only, no new deps without approval, P4
states, keyboard + a11y labels, `npm run build && check && lint &&
audit:computed-styles` + Playwright + axe; screenshots before/after; cheap
critic pass.

| # | Slice | Owning files (disjoint) | Server/API dep | Wave |
|---|---|---|---|---|
| U1 | Settings shell (DSH-style modal/section list) | `web/src/lib/components/settings/**`, `routes/settings/**` or modal store | — (sections stubs first) | C |
| U2 | Providers & ACP connectors UI | `api/connectionsApi.ts`, `stores/connections.svelte.ts`, `settings/ProvidersSection.svelte` | S12 | C |
| U3 | Model picker options + queued switch | `molecules/ModelPicker.svelte`, `Composer.svelte`, chat store | S9 | C |
| U4 | Thread view: tool cards, activity groups, status | `ChatView.svelte`, `ToolCallCard.svelte`, `StatusBadge.svelte`, chat store | S11 | C |
| U5 | Approvals queue/notifications/toasts | `stores/approvals.svelte.ts`, `ApprovalCard.svelte`, `Toast.svelte`, header badge | approvals | C |
| U6 | MCP servers settings | `api/mcpApi.ts`, `stores/mcp.svelte.ts`, `settings/McpSection.svelte` | S1 | C |
| U7 | Workspaces/project grouping | `api/workspacesApi.ts`, `stores/workspaces.svelte.ts`, `settings/WorkspacesSection.svelte`, sidebar groups | S3 | C |
| U8 | Session search overlay (⌘K) | `molecules/SearchOverlay.svelte`, `api/searchApi.ts`, `stores/search.svelte.ts` | S4 | C |
| U9 | Compaction + aux-model settings | `settings/ModelsSection.svelte`, `CompactionMarker.svelte` | S5/S6 | C |
| U10 | Diff/PR/worktree panel | `DiffView.svelte`, `PanelTabs.svelte`, `api/forgeApi.ts` | S10/forge | D |
| U11 | Terminal panel | `TerminalPanel.svelte` (+ dependency decision) | dokk-local PTY | D |
| U12 | Remote/mobile layout + PWA polish | shell/composer/approval responsive, phone viewport specs | — | D |
| U13 | Command palette + status/notifications | `CommandPalette.svelte`, status store, keyboard map | S11 | C |
| U14 | Sidebar thread metadata/groups | `Sidebar.svelte`, `chatList.svelte.ts`, `SidebarItem.svelte` | chats projection | D |
| A1 | SwiftUI parity (optional) | `apple/Shared/Features/**` | FFI | D |

Batch **C1** (max 8): U1, U2, U4, U5, U6, U7, U8, U9. Batch **C2**: U3, U13,
U14, U10, U12, U11, A1 + refinements. Every slice ends with screenshots under
`docs/screenshots/` and a critic report; record borrowed patterns in
`t3-code-port-map.md` (MIT attribution rule in `docs/legal.md`).

## 6. Waves & checkpoints

| Wave | Theme | Lanes (parallel) | Gate | Exit artifact |
|---|---|---|---|---|
| **W-0** | Release foundation (see release plan R1/R2) | integrator + CI lane | `make check` | version tool + tag dry-run (no deploy) |
| **W-A** | Capability engines | S1–S6 + migration lane (max 6) | `make check`, `make test-db`, `server-smoke`, schema-check | MCP tools callable + gated; search semantic; compaction summary; workspace sessions |
| **W-B** | T3 control plane (server) | S7–S9, S11, S12 (max 5) | above + ACP E2E + permission mode tests | registry/real agents, modes persisted, options/queued, status events |
| **W-C** | UI swarm | 8 UI lanes per batch + 1–2 critics | `make web-check`, Playwright, axe, screenshots | settings/providers/MCP/workspaces/search/compaction/approvals/status UI |
| **W-D** | Deep surfaces & remote | forge/worktree, diff/PR, terminal, mobile, optional Apple | per-tree gates + full `make check` | worktree/branch + diff/PR; phone remote; optional iOS parity |
| **W-E** | Hardening + release | integrator + docs lane | all gates + `make release`/tag dry-run → beta | beta release with updated cards/coverage/port map |

Each wave: refreshed demo checklist, coverage matrix, domain cards, port map,
screenshots, wave journal, and an operator-approved merge checkpoint. Every
wave ships a `beta` tag (release plan) once W-0 lands.

## 7. First dispatch queue (ready to send)

| Lane | Tier | Scope | Target |
|---|---|---|---|
| S1 MCP client | strong | MCP stdio + streamable-HTTP client, status union, reconnect, tool discovery, `mcp__<s>__<t>` registration hook | `src/mcp/**`, `mcp.json` |
| S4 search semantic | strong | pgvector semantic + hybrid ranking; `hasMore`/`complete` | `src/search/**` |
| S5 compaction | strong | summarizer via aux model, token meter, range/shadow replacement | `src/compaction/**` |
| S3 workspace-session | fast | session↔workspace association + listing | `src/workspaces/**` |
| S6 aux consumption | fast | catalog validation + effort + route lookup used by loop/compaction | `src/aux_models/**` |
| U1 settings shell + U2 providers | fast | settings modal/section chrome; providers/ACP CRUD UI | `settings/**` |
| U4 tool/status cards + U5 approvals queue | fast | thread activity cards, status badges, approval queue/toasts | chat components |
| Critic C1 | fast | screenshot critique of U1/U2/U4/U5 outputs | screenshots |

Launch order: W-0 (R1/R2) and W-A server lanes in parallel; UI batch C1 starts
after U1/U2 stubs exist; integrator wires + merges each wave.

## 8. Risks & mitigations

| Risk | Mitigation |
|---|---|
| Contract drift / invented fields | contract slice first + integrator review + `make contract-check`/citations |
| Overlapping writes | explicit globs, worktrees, integrator-only frozen files, merge train in dependency order |
| Token burn from broad reads | context pack limits, reference by path, flash for mechanical, critic on screenshots only |
| UI regressions | before/after screenshots, axe + Playwright + computed-styles + token ratchet, P4 states |
| Real agents unavailable locally | registry/configurable ACP command, bundled demo agent, emulator tests, v1 fallback |
| Self-hosted runner contention | dedicated runner users, `scripts/gate.sh` lock, deploy helper lock |
| Public-domain security | Cloudflare/WAF, TLS, signup closed after admin, rate limits, backup/restore drill |
| Release drift / bad deploy | version-check gate, tag-only releases, atomic symlink releases, auto-rollback + pre-deploy dump |
| Apple signing fragility | API key (no passwords), certs in 1Password temp keychain, dry-run workflow, manual store submit |

## 9. Decisions needed

| # | Decision | Recommendation |
|---|---|---|
| P1 | W-A engine priority vs UI first | Engines (MCP/search/compaction/workspace) first; UI batch C1 follows immediately |
| P2 | Real ACP agents to target first (Claude Code, Codex, OpenCode, …) and how operator installs/authenticates them | Operator installs; connector is config-only; keep demo agent as offline fallback |
| P3 | New deps: Sparkle (macOS auto-update), xterm.js (web terminal), markdown renderer | Approve Sparkle; defer xterm; keep plain code rendering |
| P4 | Settings surface: modal over chat (T3/DSH) vs dedicated route | Modal shell with sections (DSH pattern), deep-linkable hash |
| P5 | Apple parity timing | After W-D web remote/surfaces; optional |
| P6 | Concurrency/budget: 8 lanes max, flash for UI | Adopt; track per-wave in journal |

## 10. Definition of done (each wave)

- Feature works from the web UI (or API for server-only slices), demoable via
  `make demo`; loading/empty/error/cancel/keyboard/a11y covered.
- Contract slice + domain card + tests updated; coverage matrix + `t3-code-port-map`
  updated; screenshots for UI; no new secrets/deps without approval.
- Gates: `make check`; server lanes `make test-db` + `server-smoke`; web
  `make web-check` (build/check/lint/computed-styles/axe/Playwright).
- Operator-approved merge checkpoint; beta tag after W-0.

## 11. Decisions resolved (2026-12-30)

| # | Resolution |
|---|---|
| P1 | **W-A engines first**, then UI batch C1 (as recommended). |
| P2 | Support **as many ACP agents as possible**: ACP registry + local-command entries for Claude Code, Codex, OpenCode, Grok Build, Antigravity, Kiro, Pi, Muse Code, fx, GitHub Copilot, plus any ACP command. Operator installs/authenticates agents; no credentials in repo; bundled demo agent stays the offline fallback. |
| P3 | Deps approved: **Sparkle** (macOS updates) + **markdown renderer**; `xterm.js` deferred to the terminal slice. |
| P4 | Settings = modal shell + sections (DSH/T3 pattern), deep-linkable. |
| P5 | Apple parity after W-D web remote/surfaces. |
| P6 | Adopt 8-lane cap + flash for UI; track per-wave in the journal. |

## 12. File viewers + naming (2026-12-30)

Plan: [`file-viewers-2026-12-30.md`](file-viewers-2026-12-30.md). Adds:
**S13** `workspace-files` server API (read-only, session/workspace-authorized,
paged text/bytes, listing/search, path confinement + caps), **S14** `workspace-changes`
(git diff, later), **U15** Files panel + tree, **U16** document preview
(Markdown/text/code/images/PDF), **U17** read-only code viewer, **U18** file links
in chat, **A-FILES** Apple workspace-files viewer via FFI. Naming (TD-8): rename
`dokk-owui` → `dokk-client` (types `DokkClient`/`DokkError`), keep `dokk-domain`
or later `dokk-protocol`; new artifacts use DSH-inspired `workspace-files` /
`workspace-changes` / `WorkspaceFilesPanel` / `DocumentPreview` / `CodeViewer` /
`DokkWorkspaceFile*`; README/architecture drop OWUI branding while vendor
citations + legal notices stay. Wave placement: S13 after S3; U15–U18 in W-C
(U15/U16 first); A-FILES + S14 in W-D.

## 13. W-A status (2026-12-30)

Landed in `feat/wave-a-engines` (subagent quota interrupted the lanes; the
integrator completed/verified the wiring):

- **S1/S2 MCP** — live stdio + streamable-HTTP client, per-server runtime with
  reconnect/backoff + status union, `mcp__<server>__<tool>` tools registered in
  the agent loop (lazy mount before a turn). Open: MCP tool approval gating,
  boot-time reconcile, atomic generation swap, per-user runtime isolation.
- **S3 workspace↔session** — `workspace_sessions` (migration 0009),
  attach/list/detach + ownership negatives, `GET /workspaces/{id}/sessions`.
- **S4 search** — `message_embeddings` (migration 0008) + embedder backfill,
  hybrid lexical/semantic ranking, best-effort fallback. Open: workspaces scope
  join.
- **S5 compaction** — model summarizer via aux/provider, chars/4 token meter,
  range derivation, `shadow_history` helper. Open: loop wiring of the shadow
  history.
- **S6 aux** — catalog + per-model effort validation + `resolve` helper.

Next: TD-8 `dokk-owui` → `dokk-client` rename + README cleanup, session-event
HTTP read path, AgentBackend/capability-registry seams, contract→client types,
then file-viewer slices (S13/U15–U18/A-FILES).

## 14. Architecture wave (W-B) status — 2026-12-30

Swarmed as four lanes (rename / agent-seam / typegen / workspace-files) plus the
lead's sessions domain; integrated on `feat/wave-a-engines`:

- **TD-8 rename** — `crates/dokk-owui` → `crates/dokk-client`, `DokkClient`,
  `DokkClientError` (the wire error; UniFFI `DokkError` stays flat and unchanged),
  `DokkClientModel*`; skill `dokk-wire-check`; gates/baselines/cards/README/
  architecture updated. Remaining optional: `dokk-domain` → `dokk-protocol`,
  Apple target names.
- **AgentBackend seam + capability registry** — `agent/backend.rs`
  (`AgentBackend`, `TurnRequest`, `BackendSelection`), one turn executor in
  `completions/stream.rs`; `agent/capability.rs` (`CapabilityRegistry`,
  `ApprovalPolicy` auto/ask/deny, sources native/MCP/workspace-files/git).
  MCP tools ask under supervised/auto-accept-edits and auto-run under
  auto/full-access; native tools keep their declared policy (default auto).
  The loop consults policy before execution; `Ask` → durable approval,
  `Deny` → blocked result. Open: ACP-side capability listing; boot reconcile.
- **Session event log read path** — new `sessions` domain:
  `GET /api/v1/sessions/{id}/events?after_seq=` (owner-checked, 0-based seq
  cursor, `nextSeq`); contract slice + card + flow/HTTP tests. Open: `limit`/
  `hasMore` pagination.
- **Contract → TS types** — `scripts/gen-contract-types.py` generates
  `web/src/lib/api/generated/contract.ts` (199 schemas / 273 operations from 26
  slices) + `web/src/lib/api/generated/contract.check.ts`; 32 self-tests;
  `make contract-types-check` wired into `CHECK_LINUX_GATES`. Known divergence:
  `UserInfoResponse` in groups/users is merged (warned); reconcile slices then
  flip `--strict-conflicts`. Rust/Swift codegen deferred.
- **S13 `workspace-files` server domain** — read-only
  `GET /api/v1/workspaces/{id}/files`, `.../file/stat`, `.../file/text`,
  `.../file/raw`, `POST .../files/search`; workspace ownership, roots from
  ordered resources, traversal/symlink confinement, caps (2000 entries, 5000
  lines / 2 MiB text page, 2 MiB raw window, 32 MiB file, search 500 dirs /
  5000 files / 200 matches), error codes `<code>: message` on the standard
  envelope. No new tables or deps.
- **Web U15–U18** — `web/src/lib/components/files/*` (WorkspaceFilesPanel,
  FileTree, DocumentPreview, CodeViewer, FilePathLink/Text), store + API
  client; Markdown via `marked`+`dompurify` (dynamically imported), code
  viewer without CodeMirror, images/PDF via blob URLs, CSV table, desktop
  right column + mobile `aria-modal` sheet; Playwright `files.spec.ts`
  (26 total tests green, axe green).
- **A-FILES (Apple)** — `dokk-client` `WorkspaceFilesResource` (5 methods +
  MockTransport wire tests), `dokk-core` flat `DokkWorkspaceFile*` records +
  5 `DokkController` methods + tests, `DokkBridgeProtocol`/mock/real bridge,
  `WorkspaceFilesView` + `FilePreviewView` + chat "Files" sheet, Swift unit
  tests. Swift compile/xcframework build is unverified on the dev machine
  used here (no iOS SDK; `make ffi` needs Xcode with iPhoneOS SDK); Rust
  side and wire-coverage are green.
- **Search workspace scope** — `scope.kind=workspaces` now filters through
  `workspace_sessions` (caller-owned workspaces; empty/foreign ids yield no
  hits).
- **Next:** S14/U10 diffs (`workspace-changes`), R3/R4 tailnet deploy, FFI
  binding regeneration + Swift verification on a machine with the iOS SDK,
  web event-log replay UI, MCP boot reconcile.

## 15. W-C status (2026-12-30)

- **Sessions client + FFI** — `SessionsResource::list_events` (wire tests) and
  flat `DokkSessionEvent`/`DokkSessionEventsPage` + `list_session_events`
  replace the R6 stubs; wire coverage `sessions 1/1/1/0`.
- **S14/U10 workspace-changes + Diff tab** — owner-checked read-only git
  changes list + per-file diff (`numstat`, 2 MiB diff cap, 2000-file cap, 10 s
  timeout, path/ref confinement, non-git root honest); web Changes/Diff tab
  in the Files inspector. Contract slice adds 3 schemas / 2 operations (27
  slices, 202 schemas, 275 operations). Client/FFI for workspace-changes still
  pending.
- **R3/R4 tailnet deploy** — deploy helper, provisioning script, secret
  bootstrap, backup timer, `release.yml` `deploy-server` job (stable tags,
  self-hosted `dokk-deploy` runner, production environment), ops/release docs.
  Operator-run steps remain (sudo provisioning on rocket-server, 1Password,
  runner registration, reviewer env, staging/rollback drill); no live host
  access from the dev box.
- **Apple verified** — Xcode 26.6 installed; `make ffi` rebuilt the XCFramework
  + bindings; `swift build` OK (DokkMac + DokkiOS); `swift test` 50 tests / 11
  suites green (includes `WorkspaceFilesModel` + `WorkspaceFilePreviewModel`).
  Machine note: `xcode-select` still points at CommandLineTools, so builds use
  `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer` until the operator
  runs `sudo xcode-select -s ...`; SwiftPM needs full-access sandbox for its
  nested compiler sandboxes/caches.

## 16. Web design-system two-wave push (2026-12-31)

Live queue. Do not treat §1/§5/§7 open lists as current without this section.
Tree at dispatch: chat shell, provider dialog, five dark themes, public
`/gallery`, files/preview/diff, basic model dropdown. Token contract v0.6.0
is frozen on `cursor/web-design-system-90de` before UI lanes start.

Integrator-owned: `design/tokens.json`, `design/tokens.schema.json`,
`scripts/**`, `Makefile`, `.github/**`, migrations, generated token outputs,
plan/port-map refresh. UI lanes use existing tokens and report missing ones.

| Lane | Owner files | Depends | Gate |
|---|---|---|---|
| A Shared components | `web/src/lib/components/atoms/**` + assigned molecules only | tokens v0.6.0 | `npm run check` + computed-styles |
| B Settings shell | `web/src/lib/components/settings/**`, `web/src/routes/+page.svelte`, `web/src/lib/stores/preferences.svelte.ts` | A atoms, tokens | same + keyboard/hash |
| C Model selector | `web/src/lib/components/organisms/ChatView.svelte`, new `molecules/ModelPicker.svelte` | tokens; `ModelSummary` `{id,name}` only | same |
| D Gallery | `web/src/routes/gallery/**`, `web/tests/gallery.spec.ts` | A–C surfaces as fixtures if needed | Playwright gallery + axe logged out |
| E File viewer | `web/src/lib/components/files/CodeViewer.svelte`, `web/tests/files.spec.ts` | code/diff tokens | files Playwright |
| F Critic | read-only screenshots + changed components | D screenshots | ranked issues, no edits |
| G Demo seed | `scripts/demo-seed*`, ignored credential file, docs | Wave 1 UI | seed twice, prod refuse |
| H CI/timing | `.github/workflows/**`, cache keys | measured baseline | existing gates preserved |

Wave 1 exit: complete gallery, settings + model selector, `make web-check`,
before/after screenshots, Swift token outputs current, component behavior spec
for the later Apple wave. No Swift UI port. Wave 2 exit: opt-in demo seed,
timing comparison, release prep without tagging or deploying.

Syntax highlighting stays a decision: no editor dependency this wave.
