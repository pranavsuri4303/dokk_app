# Dokk smart-subagent dispatch plan

Status: **operational plan** for parallelizing the DeepSeek-Harness → Dokk port.
Companion to [`dsh-port-research-2026-12-28.md`](dsh-port-research-2026-12-28.md)
(the decisions + feature map) and [`_invariants.md`](../agents/_invariants.md)
(the binding rules). This file is the dispatch contract: which subagent does what,
on which files, with which model and gate.

## 1. Model routing

Two tiers only; pick by *packet type*, never by size alone.

| Tier | Model | For |
|---|---|---|
| **strong** | `deepseek-v4-pro` (rocket-server: `qwen3.8-max`/`deepseek-v4-pro`) | seams, contract slices for the core loop, durable approvals, MCP manager, compaction, token extraction, all `_invariants`/rule/contract-tooling changes, the integrator |
| **fast** | `deepseek-flash` (rocket-server: `qwen3.8-flash`/`deepseek-v4.1-flash`) | mechanical ports (git URL parse, wire tests), capability contract slices, domain cards + skills, SwiftUI/Svelte primitive porting + snapshots, settings rows/cards |

Rule for dispatchers: a **fast** agent must receive (a) the exact DSH `file:line`,
(b) the exact Dokk owning file(s), (c) the acceptance gate, and (d) an explicit
"do not invent seams/contracts" note. A **strong** agent owns decisions.

## 2. Dispatch protocol

1. **Disjoint write scopes.** Every packet owns an enumerated, non-overlapping file
   set. Shared/frozen files are integrator-only; a lane that needs one stops and
   messages the integrator (R2). Write-scope overlap is advisory, not a lock — so
   the integrator *also* keeps them disjoint by construction.
2. **Self-contained prompt.** Each subagent gets: repo conventions, DSH reference
   `file:line`s, owning files, the R6 stub shape (`NotImplemented`/`Unimplemented`,
   never `todo!()`), and the fast-lane gate. No shared conversation context.
3. **Fast-lane gate, not full `make check`.** Per-packet gate from §3.3 of the
   research doc. The integrator runs the full gate at wiring/checkpoint time.
4. **No commits by lanes.** Lanes write files and report; the integrator ff-merges
   at a wave-level checkpoint after the deterministic gate bundle is green
   (operator directive 2026-12-24). Lanes never push; `gh` is operator TTY only.
5. **Model pinning.** Subagents are always spawned with an explicit
   provider+model (`deepseek-account/deepseek-flash` or `.../deepseek-v4-pro`);
   never the unset default.

## 3. Wave 0 dispatch (this wave)

| Packet | Owned files (disjoint) | Model | Gate | Deps |
|---|---|---|---|---|
| **W0-Foundation (integrator)** | `docs/agents/_playbook.md` (create), root `AGENTS.md`, `docs/agents/_invariants.md`, `scripts/check-citations.py`, `scripts/check-agents-docs.py`, `.gitignore`, delete `CLAUDE.md` | strong (lead) | `make agents-check` + `citations-check` | — |
| **W0-F-refactor** | mechanical `CLAUDE.md`→`docs/agents/_playbook.md` refs in `README.md`, `SPEC.md`, `docs/api/domains/*.json` (existing 16), `apple/Shared/DokkBridge.swift`, `crates/dokk-cli/src/config.rs`, `crates/dokk-owui/src/lib.rs`, `crates/dokk-owui/src/mock/guard.rs`, `scripts/check-realtime.py` | fast | `make contract-check` + `cargo fmt` | W0-Foundation naming |
| **W0-B1** | `docs/api/domains/agent.json`, `docs/api/domains/approvals.json` | strong | `make contract-check` | citation convention |
| **W0-B2a** | `docs/api/domains/mcp.json`, `docs/api/domains/workspaces.json` | fast | `make contract-check` | citation convention |
| **W0-B2b** | `docs/api/domains/search.json`, `docs/api/domains/compaction.json` | fast | `make contract-check` | citation convention |
| **W0-B2c** | `docs/api/domains/aux-models.json`, `docs/api/domains/forge.json` | fast | `make contract-check` | citation convention |
| **W0-D** | `docs/agents/{agent,approvals,mcp,workspaces,search,compaction,aux-models,forge}.md` cards, `docs/agents/_records.md`, `.agents/skills/dokk-dsh-port/SKILL.md`, migrate `.claude/commands/*`→`.agents/skills/dokk-*/SKILL.md`, delete `.claude/commands` + `.claude/agents` | fast | `make agents-check` | citation convention + naming |
| **W0-C-research** | `docs/plans/dsh-tokens-mapping.md` (proposed `tokens.json` delta — does **not** edit frozen `design/tokens.json`) | fast | prose artifact; integrator applies | — |

**Launch order:** W0-Foundation naming first (integrator), then all lanes in
parallel; W0-C-research is fully independent. The integrator regenerates
`docs/api/openapi-subset.json` (`make contract`) and runs the full gate last.

## 4. Waves 1–5 job cards (summary)

From [`dsh-port-research-2026-12-28.md`](dsh-port-research-2026-12-28.md) §3.5.
Each wave is the same shape: integrator owns seams/frozen wiring; strong lanes own
the loop/approvals/MCP/compaction core; fast lanes own mechanical ports and UI
primitives.

| Wave | Strong lanes | Fast lanes | Gate |
|---|---|---|---|
| 1 — Server loop core | turn loop + provider tool-call parsing; tool registry/pipeline; durable approvals; `session_events` migration | wire RAG `retrieve()`; wire-shape tests | `cargo test -p dokk-server` + `make test-db` + `server-smoke` |
| 2 — Capabilities | MCP manager; compaction; aux-model router | workspace registry; search FTS+pgvector index + stream | per-domain tests + `test-db` |
| 3 — Native capabilities | CUA helper (deferred) | git remotes/upstream/GitHub + worktree; FFI `mcp`/`search`/`git` fill-in | `cargo test -p dokk-local` + `make ffi` + `swift test` |
| 4 — UI system | styling gates; composer/chat + approval card | primitives; settings shell + cards; AppFrame/sidebar + workspace list | `make check` + snapshots + `web-check` |
| 5 — Integration + Settings | FFI flat-record wiring | settings tabs; 501 self-settings + `users.settings` + `group_ids`; snapshot baselines + record target | `make check` + `test-db` + `web-check` + `swift test` |

## 5. Checkpoint protocol

- Lanes write + report; **no lane commits, merges, or pushes.**
- Integrator: regenerate aggregate contract, run the full deterministic gate bundle
  (`make check` + domain flow tests + `make test-db` for server lanes), then present
  a **wave-level checkpoint** naming every lane merge + push for one explicit
  operator approval (per the checkpoint directive).
- `gh` PR commands are printed for the operator's TTY, never run non-interactively.
