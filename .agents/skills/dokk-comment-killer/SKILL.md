---
name: dokk-comment-killer
description: Remove stale or narrational code comments while preserving legal, protocol, API, and safety documentation. Use during a requested cleanup or before a quality checkpoint.
---

# Dokk comment killer

The goal is to make comments earn their place without hiding a contract or
safety rule. Read the root `AGENTS.md` comment keep-list and
`docs/agents/_invariants.md` before editing.

## Keep

- Legal and license notices.
- Foreign-library, wire-protocol, platform, or database constraints that affect
  correctness.
- Public API contract docs and real public `# Errors`, `# Panics`, or safety
  docs.
- Issue, RFC, or specification links that preserve provenance.

## Remove or rewrite

- Comments that narrate the next line, restate a function/type signature, or
  explain an obvious name.
- Stale TODOs and historical narration that no longer guides a decision.
- Empty stub error docs that only repeat that an operation is unimplemented.
- Long explanations better owned by the relevant agent card or plan.

When a comment is useful, state the constraint, reason, or consequence. Don’t
change behavior while cleaning comments. Don’t delete public documentation just
to lower a density score, and don’t add comments to make code look self-explanatory.

## Workflow

1. Read the touched code and nearby tests first. Use
   `python3 scripts/check-comment-density.py --report 20` to find existing
   high-density files when the task includes a broader cleanup.
2. Clean only the authorized files. Preserve the keep-list above and existing
   public API behavior.
3. Run `make comment-check` (or the lane-scoped check specified by the owner).
   New files must remain under the checker’s 0.30 comment ratio; existing files
   must stay within their committed baseline.
4. Never loosen or regenerate the baseline just to hide a failure. Baseline
   updates are integrator-owned and belong to a deliberate TD-1 cleanup pass.

