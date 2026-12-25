---
name: dokk-agents-fresh
description: Keep Dokk AGENTS.md cards and agent adapters current. Use when changing seams, paths, gates, crate ownership, or when an agent card looks stale.
---

# Keep agent docs fresh

Agent cards go stale when code moves and the card does not. Update the nearest card in the same change.

## When a change lands

Update the matching `AGENTS.md` if you change any of:

- owned paths or frozen files
- exemplar files
- gate commands
- crate/app seams
- nested card list in root `AGENTS.md`

Do not copy `_invariants.md` or the five contract rules into crate cards. Point at them.

## What not to put in cards

- HEAD SHAs, dates, "next phase is…"
- lane playbooks
- restated function signatures
- harness-only model names

## Check

```sh
make agents-check
```

If the gate fails, fix the card or the root map. Do not weaken the gate.
