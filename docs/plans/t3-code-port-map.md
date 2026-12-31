# T3 Code → Dokk port map

> Parallel execution: [`port-swarm-2026-12-30.md`](port-swarm-2026-12-30.md) (server slices, UI agent swarm, token/context budget). Release/versioning plan: [`release-ops-2026-12-30.md`](release-ops-2026-12-30.md). File viewers + naming: [`file-viewers-2026-12-30.md`](file-viewers-2026-12-30.md).

Status: **Reconciled 2026-12-31** (`main` @ `361b8d2`). ACP connector + demo,
sidebar, approvals, files/diff, and providers UI have landed. Settings shell
and a searchable provider/model picker remain this wave. T3 Code studied via
[t3.codes docs](https://t3.codes/docs) and the MIT repo
[`pingdotgg/t3code`](https://github.com/pingdotgg/t3code); ACP protocol authority is
[agentclientprotocol.com](https://agentclientprotocol.com) (v2 spec, v1 fallback).
T3 is a *control plane* (host drives external agents), MIT © T3 Tools Inc; Dokk is
MIT © Pranav Suri. We port concepts/patterns, not code, and we never use the T3 name,
logo, or imply affiliation (MIT grants no trademarks).

## What T3 is (summary)

Host-vs-clients: a host server runs the coding agents already installed on the machine
(Claude Code, Codex, Grok Build, OpenCode, Antigravity, Kiro, Pi, Muse Code, fx, Copilot,
or any ACP agent) and gives web/desktop/iOS/Android clients one interface. Event-sourced
server (commands decide without I/O, commit events+projections+outbox in one tx, effects
after commit); per-thread git worktrees; remote-first (T3 Connect over Cloudflare tunnel,
direct LAN/Tailscale); native terminals; ACP Registry + "local ACP command" providers;
provider→model→config-options picker; per-thread permission modes (Supervised /
Auto-accept edits / Auto / Full access).

## Port table

| # | T3 concept | Dokk home | Verdict | Status |
|---|---|---|---|---|
| 1 | ACP connector runtime (spawn, NDJSON stdio, initialize, session/new, session/prompt, session/update, request_permission, cancel, close) | `crates/dokk-server/src/acp/` | **Adapt — P0** | Landed (Wave 3) |
| 2 | Local ACP command (executable + literal args + display name, no shell) | `connections` kind `acp` + `config{command,args,display_name}` | **Adapt — P0** | Landed (Wave 3) |
| 3 | ACP Registry catalog + SHA-256 installer | future providers domain | **Skip → later — P2** | — |
| 4 | `session/request_permission` → durable approval (hold request, options, native id) | `approvals` + `acp` bridge | **Adapt — P0** | Landed (Wave 3) |
| 5 | Per-thread permission modes (Supervised / Auto-accept edits / Auto / Full access) | thread meta + approvals policy | **Adapt — P0** | Landed (Wave 4, request-scoped) |
| 6 | Provider → model → options picker (ACP `configOptions`, custom models, defaults) | `models` + web picker (`ChatView` + `molecules/`) | **Adapt — P0** | Basic dropdown landed; searchable picker this wave. `configOptions`/queued switch stay gallery fixtures until the server contract exists |
| 7 | Thread view, sidebar/project grouping, Working/status sections | web `Sidebar`/`chatList` | **Port — P1** | Sidebar landed; project grouping later |
| 8 | Composer queue/steer, cancel ordering | web `Composer` + server loop | **Adapt — P1** | Composer + stop landed; queue/steer later |
| 9 | Approval cards + tool-call cards + collapsible activity | web `ChatView`/`ChatBubble` + `session_events` | **Port — P1** | Landed (Wave 3) |
| 10 | Status vocabulary (busy / waiting / needs-approval / done) | realtime + web stores | **Port — P1** | Landed (Wave 3) |
| 11 | Diff viewer (turn/uncommitted/branch/commits) | web Files inspector Diff tab + `CodeViewer` | **Adapt — P1** | Landed (S14/U10); polish this wave. No T3 source copied |
| 12 | Terminal surface | `dokk-local/pty.rs` | **Skip — P2** | — |
| 13 | Per-thread git worktrees | `forge` seam | **Skip now — P2** | — |
| 14 | Event-sourced server + typed RPC socket | `session_events` + socket.io | **Skip rewrite; port semantics** | keep socket.io floor |
| 15 | Mobile/remote layout (phone thread list, approval cards, composer) | iOS app + shared views | **Adapt — P1** | Wave 4 (Apple parity optional) |
| 16 | Subagents, side chats, workflows, browser, devices, source-control/secrets connectors | — | **Skip this wave** | — |
| 17 | MCP-over-ACP bridge / passing Dokk tools to ACP agents | `mcp` | **Skip now; adapt later** | — |

## ACP connector design (what we build)

- **Transport:** one child process per thread (simplest; T3's shared-process multiplexing
  is deferred). NDJSON newline-delimited JSON-RPC 2.0 over stdio; bounded line buffer;
  stderr captured for diagnostics only; shell-free argv.
- **Lifecycle:** spawn → `initialize` (negotiate protocolVersion 2, fall back to v1) →
  `session/new` → `session/prompt` → consume `session/update` notifications → on
  `session/request_permission` create a durable approval and hold the JSON-RPC request
  open → on decision reply `{outcome:{selected|rejected|cancelled}}` → on `state_update
  idle/end_turn` finish the turn → `session/cancel` (stop) / `session/close` (cleanup).
- **Stream mapping:** `agent_message_chunk` → text deltas (`response.output_text.delta`);
  `tool_call_update` → tool-call events (`agent:tool` realtime kind); `state_update
  requires_action` → "needs approval" status.
- **Approvals:** reuse the durable `ApprovalService`; add a decision channel so the
  connector can await the HTTP decide/cancel. On expiry/cancel/process exit, reply
  `cancelled` (never treat an error or a missing/unknown option as approval). ACP pending
  approvals die with the process — keep the DB row for audit and mark cancelled on
  disconnect.
- **Permission policy (Wave 4):** map ACP tool kinds (read/search/think never ask;
  Supervised asks; auto-accept-edits allows in-workspace edit/delete/move with canonical,
  symlink-aware path containment; auto/full auto-approve). Default Dokk to **Supervised**
  (safety inversion of T3's Full-access default); fall back to Supervised if a saved mode
  disappears.

## Demo fallback (no local agents/keys on the dev Mac)

- **Direct provider:** offline `DemoProvider` (`completions/providers/demo.rs`) streams a
  canned reply; registered under `base_model_id` prefix `demo:`.
- **ACP agent:** bundled `scripts/demo-acp-agent.mjs` (Node, dependency-free) speaks ACP v2
  over stdio — streams a message, emits a `tool_call_update`, then a
  `session/request_permission` for an approval-gated command; approve → completes the
  tool; reject/cancel → cancels it. Registered as a local ACP command
  `{command:"node", args:["scripts/demo-acp-agent.mjs"], display_name:"Demo ACP Agent"}`.
  Real agents (Claude Code etc.) are a config change, not code.

## UI: sidebar adaptation (landed with the sidebar polish)

Screenshots: `docs/screenshots/sidebar-before-*.png` and `sidebar-after-*.png`
(sign-in, empty, chats, collapsed, mobile).

| Pattern (source) | Dokk adaptation |
|---|---|
| No primary "New thread" button; quiet search + ghost action (T3 Code) | 32px ghost `New chat` row + filled low-contrast search; no white slab button |
| Inactive rows muted (~75% ink), hover restores full text; active neutral 11% white; no per-row borders (T3 Code) | inactive `onSurfaceSecondary`; hover/active `color-mix(onSurface 6%/12%)`; no icons on expanded thread rows |
| 36px rows, 4px gaps, section labels 12px muted (T3 Code); 32px rows, 2px gaps (DSH); 42px rail/rounded rows (Open WebUI) | 32px rows, 2px gaps, 11px uppercase `Chats` label; 48px collapsed rail with 32px icon buttons |
| Header: wordmark + collapse; footer utility rows; quiet hairlines (T3/DSH/OWUI) | brand mark + `Dokk` wordmark + ghost collapse; `surfaceContainerHigh` hairlines only; footer `Settings / user / Sign out` |
| Collapsed rail: centered icons, labels still accessible (DSH) | 48px rail, visually-hidden labels + `aria-label`/`aria-current`, rail keeps brand/expand/New chat |

Deliberately skipped now: resizable sidebar, Working/Settled shelves and project
grouping, `⌘N` hint tooltips, per-row project badges/branches/times, footer
utility-icon-only rail (T3) — revisit with projects/workspaces UI. No T3 code
was copied; patterns were re-implemented with Dokk tokens. Attribution recorded
in `docs/legal.md`.

## Attribution

If any T3/ACP logic is closely adapted (e.g. the `clientPolicy` path-containment rule),
keep the source's copyright+permission notice and record it in `docs/legal.md`. This plan
re-implements behavior from the ACP spec and T3 docs rather than copying T3 source;
citations are recorded here and in the `agent`/`connections` contract slices.
