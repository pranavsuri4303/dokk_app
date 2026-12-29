---
name: dokk-lane-review
description: On-demand, operator-requested judgment review of a lane diff after the deterministic gates are green. Use only when the operator explicitly asks for LLM review; returns APPROVE or REQUEST_CHANGES.
---

# Lane review <lane-branch>

> **Not mandatory (operator directive 2026-12-24).** The deterministic gate bundle
> + flow tests + HTTP smoke are the merge bar. Run this only when the operator
> explicitly requests LLM judgment on a diff (e.g. security-sensitive or
> architecture-heavy changes). The gate bar must already be green.

**Deterministic gates decide first (P7).** `make check` now runs them all:
fmt, clippy, nextest+cargo doctests, tokens, contract slices, secret scan,
citation validator (`check-citations.py` — slices **and docs**), wire-test
coverage (`check-wire-coverage.py`), comment-density ratchet, realtime
rule-2/3 checks, swift-format lint, shellcheck. Additionally run
`python3 scripts/check-frozen-files.py --base main --domain <lane domains>`
(R2 freeze + R1 ownership). Refactor lanes:
`python3 scripts/check-refactor-preservation.py --base <base> --pairs <old=new,…>`
(code identity is a gate). Pure-replay rebases (patch-id equality + green
gates) carry the prior APPROVE — no re-review (`dokk-merge-train` step 0). Cite
gate output; **never re-judge by eye what a gate already decided**. If a
gate is red, the verdict is REQUEST_CHANGES with the gate output — no LLM
re-derivation.

**Mechanics (incident-hardened):**
- NEVER `git checkout` the lane branch in the root checkout — a worktree holds
  it (fatal: already used by worktree). Use `git diff main..<branch>`,
  `git show <branch>:<path>`, or read files under the lane worktree path.
- Contract slices: query with `jq`. Never Read the aggregate
  `openapi-subset.json` or any file >256KB whole (Read refuses; use jq/offset).
- Review the diff, not the repo. No repo tours.

**Judgment scope (what scripts cannot encode):**
- Five OWUI rules semantics: DAG flattener edge cases (branching, mid-branch
  currentId, orphans), unit-conversion intent, auth-split intent, rule-3 quad
  semantics, subagents-as-model-ids.
- R-invariant intent beyond globs: layering (P2 — wire types never leak past
  FFI), seam discipline (P3), stub hints useful (R6).
- Security judgment: fixture scrub completeness (R9 checklist: tokens, emails,
  names, chat content, titles, paths, avatars, URLs), auth flow intent
  (state-before-success, single-flight refresh), FFI callback thread-safety
  (off-lock, off-main), Swift concurrency (stored tasks cancelled, `.task(id:)`,
  empty≠error, no stale-state races).
- UI lanes: P4 bar (distinct loading/empty/error, cancellation, keyboard,
  a11y, tokens-only).
- Comment clarity: bloat is a finding only when it obscures logic; bulk
  reduction is TD-1 (ratchet gate holds the line meanwhile).

Output APPROVE or REQUEST_CHANGES with numbered findings citing file:line.
Verdict on the rebase diff if conflicts were resolved — prior approval is void.
When run under a wave workflow, record the verdict:
`python3 scripts/wave-journal.py put <wave> '<lane>:review:<head-sha>' --file <json>`.
