# T3 Code → Dokk port map

> Parallel execution: [`port-swarm-2026-12-30.md`](port-swarm-2026-12-30.md) (server slices, UI agent swarm, token/context budget). Release/versioning plan: [`release-ops-2026-12-30.md`](release-ops-2026-12-30.md). File viewers + naming: [`file-viewers-2026-12-30.md`](file-viewers-2026-12-30.md).

Status: **Reconciled 2027-01-02** (`main` @ `40683fe`, v0.4.1). ACP connector
(per-turn v2), sidebar, approvals, files/diff, Settings (Appearance/Providers),
and ranked searchable `ModelPicker` in `ChatHeader` have landed (`web/AGENTS.md`).
See [coverage](../coverage.md) for server and SDK capabilities and the
[live queue](live-queue.md) for dispatch order.

T3 Code studied via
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
| 1 | ACP connector runtime | `crates/dokk-server/src/acp/` | **Adapt — P0** | v2 per turn with best-effort close; v1 fallback, cancel, reconnect and resume pending |
| 2 | Local ACP command (executable + literal args + display name, no shell) | `agent/backend.rs::acp_agent_for_model` | **Adapt — P0** | Reads `meta.acp` on a model with `acp:` base id |
| 3 | ACP Registry catalog + SHA-256 installer | future providers domain | **Skip → later — P2** | — |
| 4 | `session/request_permission` → durable approval (hold request, options, native id) | `approvals` + `acp` bridge | **Adapt — P0** | Landed (Wave 3) |
| 5 | Per-thread permission modes (Supervised / Auto-accept edits / Auto / Full access) | `completions/routes.rs` + approvals policy | **Adapt — P0** | Per-request mode only; persistence and edit containment open |
| 6 | Provider → model → options picker (ACP `configOptions`, custom models, defaults) | `models` + web `molecules/ModelPicker.svelte` in `ChatHeader` | **Adapt — P0** | **Landed** ranked searchable picker + Providers settings (`web/AGENTS.md`). Open: `configOptions`/queued switch until server contract exists (live-queue) |
| 7 | Thread view, sidebar/project grouping, Working/status sections | web `Sidebar`/`chatList` | **Port — P1** | Sidebar landed; project grouping later |
| 8 | Composer queue/steer, cancel ordering | web `Composer` + server loop | **Adapt — P1** | Composer + stop landed; queue/steer later |
| 9 | Approval cards + tool-call cards + collapsible activity | web `ChatView`/`ChatBubble` + `session_events` | **Port — P1** | Landed (Wave 3) |
| 10 | Status vocabulary (busy / waiting / needs-approval / done) | realtime + web stores | **Port — P1** | Landed (Wave 3) |
| 11 | Diff viewer (turn/uncommitted/branch/commits) | web Files inspector Diff tab + `CodeViewer` | **Adapt — P1** | Read-only changes list + per-file unified diff landed |
| 12 | Terminal surface | `dokk-local/pty.rs` | **Skip — P2** | — |
| 13 | Per-thread git worktrees | `forge` seam | **Skip now — P2** | Contract slice only; runtime deferred (lane **F**) |
| 14 | Event-sourced server + typed RPC socket | `session_events` + socket.io | **Skip rewrite; port semantics** | keep socket.io floor |
| 15 | Mobile/remote layout (phone thread list, approval cards, composer) | iOS app + shared views | **Adapt — P1** | Later, after web; Apple parity optional |
| 16 | Subagents, side chats, workflows, browser, devices, source-control/secrets connectors | — | **Skip this wave** | — |
| 17 | MCP-over-ACP bridge / passing Dokk tools to ACP agents | `mcp` | **Skip** | Native MCP tools register lazily; no ACP bridge |

## ACP connector today

- **Transport:** newline-delimited JSON-RPC 2.0 over stdio, shell-free argv.
- **Lifecycle (shipped):** one process per turn via `run_acp_session` in
  `crates/dokk-server/src/acp/runtime.rs` — spawn → `initialize` (protocol v2) →
  `session/new` → `session/prompt` → consume `session/update` → on
  `session/request_permission` apply the request's mode. On normal completion
  the runtime sends `session/close` best-effort and terminates the child.
- **Approvals:** requests that need a decision wait on the [durable approval
  bridge](../agents/approvals.md). Auto and Full access auto-approve;
  Supervised is the default. Auto-accept edits checks tool kind (edit/delete/move),
  not canonical workspace path containment. Do not present it as workspace-confined.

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
